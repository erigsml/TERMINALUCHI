//! Mover, renombrar, copiar y colorear las notas y sus carpetas, como en el explorador de Obsidian. Nunca se pisa nada.
use super::nota::{self, Clase, Nota, llano, resolver};
use super::{Almacen, DUENO, Estado, HONDO, Proyecto, candado, hoy};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

/// Las cuatro de siempre: la app cuenta con ellas.
pub fn protegida(r: &str) -> bool { Clase::TODAS.iter().any(|c| llano(c.carpeta()) == llano(r)) }
/// La carpeta donde está. Vacía, si no está en ninguna.
pub fn madre(r: &str) -> &str { r.rsplit_once('/').map_or("", |x| x.0) }
pub fn nombre(r: &str) -> &str { r.rsplit('/').next().unwrap_or(r) }
pub fn junta(d: &str, n: &str) -> String { if d.is_empty() { n.into() } else { format!("{d}/{n}") } }
/// Cómo queda una ruta cuando `de` pasa a ser `a`. `None`: no le toca.
pub fn mudada(r: &str, de: &str, a: &str) -> Option<String> { let q = r.strip_prefix(de)?; (q.is_empty() || q.starts_with('/')).then(|| format!("{a}{q}")) }
fn hondura(r: &str) -> usize { if r.is_empty() { 0 } else { r.matches('/').count() + 1 } }

/// Por qué no se guardó lo escrito.
#[derive(Debug, PartialEq)]
pub enum Falla { /** Otro la cambió mientras tanto. */ Cambio, NoEsta, Otra(String) }

impl Almacen {
    /// Dónde está, y si es una carpeta.
    pub fn sitio(&self, r: &str) -> Result<(PathBuf, bool), String> {
        let p = self.camino(r)?;
        let m = p.symlink_metadata().map_err(|_| format!("«{}» ya no está", nombre(r)))?;
        Ok((p, m.is_dir()))
    }
    fn dentro_de(&self, d: &str) -> Result<PathBuf, String> {
        if d.is_empty() { return Ok(self.raiz.clone()); }
        match self.sitio(d)? { (p, true) => Ok(p), _ => Err(format!("«{}» no es una carpeta", nombre(d))) }
    }
    fn nombres(&self, d: &str) -> Result<Vec<String>, String> { Ok(std::fs::read_dir(self.dentro_de(d)?).map_err(|e| e.to_string())?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()) }
    /// Los nombres que ya hay ahí, para comparar sin mayúsculas ni tildes: en otros sistemas serían el mismo.
    fn ocupados(&self, d: &str) -> Result<HashSet<String>, String> { Ok(self.nombres(d)?.iter().map(|n| llano(n)).collect()) }
    fn libre(&self, d: &str, t: &str) -> Result<String, String> {
        let hay = self.ocupados(d)?;
        Ok(std::iter::once(format!("{t}.md")).chain((2..).map(|i| format!("{t} {i}.md"))).find(|n| !hay.contains(&llano(n))).unwrap())
    }

    pub fn renombrar(&self, r: &str, t: &str) -> Result<(String, usize), String> {
        let dir = self.sitio(r)?.1;
        let t = if dir { nombre_carpeta(t)? } else { format!("{}.md", nota::titulo(t)?) };
        self.mudar(r, junta(madre(r), &t))
    }
    pub fn mover_a(&self, r: &str, d: &str) -> Result<(String, usize), String> { self.mudar(r, junta(d, nombre(r))) }
    /// Cambia algo de sitio o de nombre, con todo lo que lo nombra. Devuelve la ruta nueva y en cuántas notas no se pudo corregir el enlace.
    fn mudar(&self, de: &str, a: String) -> Result<(String, usize), String> {
        let _c = candado(&self.estado)?;
        let (p, dir) = self.sitio(de)?;
        if de == a { return Ok((a, 0)); }
        if dir && protegida(de) { return Err(format!("«{de}» es una de las carpetas de la memoria: se queda como está")); }
        if dir && mudada(&a, de, "").is_some() { return Err("Una carpeta no cabe dentro de sí misma".into()); }
        if dir && madre(de) != madre(&a) && p.join(DUENO).exists() { return Err("La carpeta de un proyecto se queda en Proyectos".into()); }
        if !dir && suelta_en_proyectos(madre(&a)) { return Err("Elige la carpeta de un proyecto: suelta en Proyectos no la vería ningún agente".into()); }
        // Ella misma no estorba, para poder cambiar solo una tilde o una mayúscula; otra que se llame casi igual, sí.
        let ella = |n: &str| madre(de) == madre(&a) && n == nombre(de);
        if self.nombres(madre(&a))?.iter().any(|n| !ella(n) && llano(n) == llano(nombre(&a))) { return Err(format!("Ahí ya hay algo que se llama «{}»", nombre(&a).trim_end_matches(".md"))); }
        if dir && self.carpetas().iter().filter_map(|c| mudada(c, de, &a)).any(|c| hondura(&c) > HONDO) { return Err(format!("Queda muy adentro: caben {HONDO} carpetas, una dentro de otra")); }
        let antes = self.notas();
        std::fs::rename(&p, self.camino(&a)?).map_err(|e| format!("No se pudo mover: {e}"))?;

        // Lo que la app recuerda por su ruta: los colores, la carpeta de cada proyecto y lo que se puede deshacer.
        let mut e = Estado::leer(&self.estado);
        e.colores = std::mem::take(&mut e.colores).into_iter().map(|(r, c)| (mudada(&r, de, &a).unwrap_or(r), c)).collect();
        if dir && madre(de) == madre(&a) && suelta_en_proyectos(madre(de)) { for v in e.proyectos.values_mut().filter(|v| llano(v) == llano(nombre(de))) { *v = nombre(&a).into(); } }
        e.guardar(&self.estado);
        let mut v = self.cambios();
        if v.iter_mut().fold(false, |x, c| match mudada(&c.ruta, de, &a) { Some(r) => { c.ruta = r; true } None => x }) { self.apuntar(&v); }
        let n = self.corregir_enlaces(&antes, de, &a);
        Ok((a, n))
    }
    /// Cada enlace sigue llevando a la misma nota que antes de moverla.
    fn corregir_enlaces(&self, antes: &[Nota], de: &str, a: &str) -> usize {
        let ahora = self.notas();
        let donde: HashMap<&str, usize> = ahora.iter().enumerate().map(|(i, n)| (n.ruta.as_str(), i)).collect();
        // Solo cambian los que nombran algo de lo que se movió, o un nombre que ahora es de otra.
        let mut nombres = HashSet::new();
        for n in antes { if let Some(r) = mudada(&n.ruta, de, a) { nombres.extend([llano(&n.titulo), llano(nombre(&r).trim_end_matches(".md"))]); nombres.extend(n.alias.iter().map(|x| llano(nombre(x)))); } }
        let toca = |d: &str| nombres.contains(&llano(nombre(d)));
        let mut f = |d: &str| {
            if !toca(d) { return None; }
            let r = &antes[resolver(antes, d)?].ruta;
            let j = *donde.get(mudada(r, de, a).as_deref().unwrap_or(r))?;
            if resolver(&ahora, d) == Some(j) { return None; }
            let n = &ahora[j];
            Some(if !d.contains('/') && resolver(&ahora, &n.titulo) == Some(j) { n.titulo.clone() } else { n.ruta.trim_end_matches(".md").into() })
        };
        let mut mal = 0;
        for n in ahora.iter().filter(|n| n.enlaces.len() >= nota::LAZOS || n.enlaces.iter().any(|d| toca(d))) {
            let Ok((crudo, _)) = self.crudo(&n.ruta) else { mal += 1; continue };
            if let Some(t) = nota::reenlazar(&crudo, &mut f) && self.cambiar(&n.ruta, &nota::version(&crudo), &t).is_err() { mal += 1; }
        }
        mal
    }

    pub fn nueva_carpeta(&self, en: &str, t: &str) -> Result<String, String> {
        let r = junta(en, &nombre_carpeta(t)?);
        let _c = candado(&self.estado)?;
        if hondura(&r) > HONDO { return Err(format!("Queda muy adentro: caben {HONDO} carpetas, una dentro de otra")); }
        if self.ocupados(en)?.contains(&llano(nombre(&r))) { return Err(format!("Ahí ya hay algo que se llama «{}»", nombre(&r))); }
        std::fs::create_dir(self.camino(&r)?).map_err(|e| format!("No se pudo crear la carpeta: {e}"))?;
        Ok(r)
    }
    /// La carpeta de un proyecto, que se aparta la primera vez.
    pub fn apartar(&self, p: &Proyecto) -> Result<String, String> { let _c = candado(&self.estado)?; self.carpeta_para(Clase::Proyecto, Some(p)) }
    /// Una nota que escribe la persona. Si el nombre está ocupado o no sirve, se le busca otro: lo escrito no se pierde.
    pub fn nueva(&self, en: &str, t: &str, resumen: &str, texto: &str) -> Result<String, String> {
        let _c = candado(&self.estado)?;
        if !self.raiz.is_dir() { return Err("La carpeta de la memoria no está".into()); }
        if !en.is_empty() { std::fs::create_dir_all(self.camino(en)?).map_err(|e| format!("No se pudo crear la carpeta: {e}"))?; }
        let r = junta(en, &self.libre(en, &nota::titulo_libre(t))?);
        self.crear(&r, &super::escrita(resumen, texto, "la persona"))?;
        Ok(r)
    }
    /// Otra nota igual, en esa carpeta.
    pub fn copiar(&self, r: &str, d: &str) -> Result<String, String> {
        if suelta_en_proyectos(d) { return Err("Elige la carpeta de un proyecto: suelta en Proyectos no la vería ningún agente".into()); }
        let _c = candado(&self.estado)?;
        let crudo = self.crudo(r)?.0;
        let a = junta(d, &self.libre(d, nombre(r).trim_end_matches(".md"))?);
        self.crear(&a, &crudo)?;
        Ok(a)
    }
    /// Guarda lo que escribió la persona, si la nota sigue como se leyó. Sus propiedades no se tocan. Devuelve la versión nueva.
    pub fn reescribir(&self, r: &str, version: &str, resumen: &str, cuerpo: &str) -> Result<String, Falla> {
        let _c = candado(&self.estado).map_err(Falla::Otra)?;
        if !self.dentro(r).map_err(Falla::Otra)?.exists() { return Err(Falla::NoEsta); }
        let crudo = self.crudo(r).map_err(Falla::Otra)?.0;
        if nota::version(&crudo) != version { return Err(Falla::Cambio); }
        let t = rehacer(&crudo, resumen, cuerpo);
        self.cambiar(r, version, &t).map_err(Falla::Otra)?;
        Ok(nota::version(&t))
    }

    pub fn colores(&self) -> BTreeMap<String, u32> { Estado::leer(&self.estado).colores }
    pub fn colorear(&self, r: &str, c: Option<u32>) -> Result<(), String> {
        let _c = candado(&self.estado)?;
        let mut e = Estado::leer(&self.estado);
        match c { Some(c) => { e.colores.insert(r.into(), c); } None => { e.colores.remove(r); } }
        e.guardar(&self.estado);
        Ok(())
    }
    /// Lo que se tiró: otra que se llame igual no hereda su color.
    pub fn olvidar(&self, r: &str) {
        let Ok(_c) = candado(&self.estado) else { return };
        let mut e = Estado::leer(&self.estado);
        e.colores.retain(|k, _| mudada(k, r, "").is_none());
        e.guardar(&self.estado);
    }
}
pub fn suelta_en_proyectos(d: &str) -> bool { llano(d) == llano(Clase::Proyecto.carpeta()) }
fn nombre_carpeta(t: &str) -> Result<String, String> { nota::titulo(t).map_err(|_| "Ese nombre no sirve para una carpeta".into()) }
/// La nota con otro resumen y otro texto. Lo demás queda como estaba, también sus saltos de línea.
fn rehacer(crudo: &str, resumen: &str, cuerpo: &str) -> String {
    let props = nota::partir(crudo).0.map(|p| p.replace("\r\n", "\n"));
    let resumen = nota::una_linea(resumen);
    let antes = props.as_deref().map(|p| nota::una_linea(&nota::propiedad(p, "resumen").join(" "))).unwrap_or_default();
    let props = match props {
        None if resumen.is_empty() => None,
        p => {
            let p = p.unwrap_or_default();
            let p = if resumen == antes { p } else { nota::poner(&p, "resumen", &nota::entre_comillas(&resumen)) };
            Some(nota::poner(&p, "actualizada", &hoy()))
        }
    };
    let t = format!("{}{}\n", props.map(|p| format!("---\n{p}---\n\n")).unwrap_or_default(), cuerpo.trim_end_matches('\n'));
    let t = if crudo.contains("\r\n") { t.replace('\n', "\r\n") } else { t };
    if crudo.starts_with('\u{feff}') { format!("\u{feff}{t}") } else { t }
}

#[cfg(test)]
mod pruebas {
    use super::super::pruebas::{abre, carpeta, pide};
    use super::super::{Clase, Pedido};
    use super::*;
    fn escribe(a: &Almacen, r: &str, t: &str) { let p = a.raiz.join(r); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); }
    fn lee(a: &Almacen, r: &str) -> String { std::fs::read_to_string(a.raiz.join(r)).unwrap() }

    #[test]
    fn renombrar_corrige_los_enlaces() {
        let d = carpeta("renombra");
        let a = abre(&d);
        escribe(&a, "Persona/Cómo escribo.md", "Me enlazo: [[Cómo escribo]]");
        escribe(&a, "Skills/Uno.md", "---\nver: \"[[Cómo escribo]]\"\n---\n\n[[como ESCRIBO]] [[Cómo escribo#Tono|así]] ![[Persona/Cómo escribo]] [[Cómo escribo^b1]]\r\n| [[Cómo escribo\\|x]] | [y](Cómo%20escribo.md#Tono) |\n`[[Cómo escribo]]` [[Otra]]\n```\n[[Cómo escribo]]\n```\n");
        a.colorear("Persona/Cómo escribo.md", Some(0xff0000)).unwrap();
        assert_eq!(a.renombrar("Persona/Cómo escribo.md", "Mi tono: ñandú").unwrap(), ("Persona/Mi tono ñandú.md".into(), 0));
        assert_eq!(lee(&a, "Skills/Uno.md"), "---\nver: \"[[Mi tono ñandú]]\"\n---\n\n[[Mi tono ñandú]] [[Mi tono ñandú#Tono|así]] ![[Persona/Mi tono ñandú]] [[Mi tono ñandú^b1]]\r\n| [[Mi tono ñandú\\|x]] | [y](Mi%20tono%20ñandú.md#Tono) |\n`[[Cómo escribo]]` [[Otra]]\n```\n[[Cómo escribo]]\n```\n");
        assert_eq!(lee(&a, "Persona/Mi tono ñandú.md"), "Me enlazo: [[Mi tono ñandú]]");
        assert_eq!(a.colores().into_iter().collect::<Vec<_>>(), [("Persona/Mi tono ñandú.md".to_string(), 0xff0000)]);
        // Solo cambiar una mayúscula también vale.
        assert_eq!(a.renombrar("Persona/Mi tono ñandú.md", "mi tono ñandú").unwrap().0, "Persona/mi tono ñandú.md");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn renombrar_no_pisa_la_que_casi_se_llama_igual() {
        let d = carpeta("casi");
        let a = abre(&d);
        for (r, t) in [("Persona/Tono.md", "uno"), ("Persona/Tonó.md", "dos"), ("Skills/Ñu/a.md", "tres"), ("Skills/Nu/b.md", "cuatro")] { escribe(&a, r, t); }
        assert!(a.renombrar("Persona/Tono.md", "Tonó").unwrap_err().contains("ya hay") && a.renombrar("Skills/Nu", "Ñu").unwrap_err().contains("ya hay"));
        assert_eq!(["Persona/Tono.md", "Persona/Tonó.md", "Skills/Ñu/a.md", "Skills/Nu/b.md"].map(|r| lee(&a, r)), ["uno", "dos", "tres", "cuatro"]);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn mover_no_pisa_ni_confunde() {
        let d = carpeta("mueve");
        let a = abre(&d);
        for (r, t) in [("Persona/Tono.md", "mío"), ("Skills/Tono.md", "otro"), ("Skills/Ver.md", "[[Persona/Tono]] y [[Skills/Tono]]"), ("Skills/a/b/x.md", "")] { escribe(&a, r, t); }
        assert!(a.mover_a("Persona/Tono.md", "Skills").unwrap_err().contains("ya hay"));
        assert!(a.renombrar("Skills/Ver.md", "TONÓ").is_err() && a.renombrar("Skills/Ver.md", "../x").is_err() && a.renombrar("Skills/Ver.md", " ").is_err());
        assert_eq!((lee(&a, "Persona/Tono.md"), lee(&a, "Skills/Tono.md")), ("mío".into(), "otro".into()));
        let m = a.nueva_carpeta("Metodologías", "Añejas").unwrap();
        assert_eq!(a.mover_a("Persona/Tono.md", &m).unwrap().0, "Metodologías/Añejas/Tono.md");
        assert_eq!(lee(&a, "Skills/Ver.md"), "[[Metodologías/Añejas/Tono]] y [[Skills/Tono]]");
        // Una carpeta se lleva todo, también el color de lo de dentro.
        a.colorear("Metodologías/Añejas/Tono.md", Some(1)).unwrap();
        a.colorear(&m, Some(2)).unwrap();
        assert_eq!(a.mover_a(&m, "Skills/a").unwrap().0, "Skills/a/Añejas");
        assert_eq!(a.colores().into_iter().collect::<Vec<_>>(), [("Skills/a/Añejas".to_string(), 2), ("Skills/a/Añejas/Tono.md".into(), 1)]);
        assert!(lee(&a, "Skills/Ver.md").starts_with("[[Skills/a/Añejas/Tono]]"));
        assert!(a.mover_a("Skills/a", "Skills/a/b").is_err());
        a.nueva_carpeta("Skills/a/b", "c").unwrap();
        assert!(a.nueva_carpeta("Skills/a/b/c", "d").is_err() && a.nueva_carpeta("Skills/a", "AÑEJAS").is_err());
        assert!(a.nueva_carpeta("", "Otra").is_ok() && a.mover_a("Skills/a", "Otra").is_ok() && a.nueva_carpeta("Otra", "Más").is_ok());
        assert!(a.mover_a("Otra/a", "Otra/Más").unwrap_err().contains("adentro"));
        a.olvidar("Otra/a/Añejas");
        assert!(a.colores().is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn lo_de_la_app_no_se_mueve() {
        let d = carpeta("protege");
        let a = abre(&d);
        for c in Clase::TODAS { assert!(a.renombrar(c.carpeta(), "Otra").is_err() && a.mover_a(c.carpeta(), "Persona").is_err(), "{c:?}"); }
        // La carpeta de un proyecto cambia de nombre y sigue siendo suya; pero no sale de Proyectos.
        let p = Proyecto { clave: "carpeta:/t".into(), nombre: "tienda".into() };
        let k = a.guardar(&Pedido { proyecto: Some(p.clone()), ..pide("Precios", Clase::Proyecto) }).unwrap();
        assert_eq!(a.renombrar("Proyectos/tienda", "La tienda").unwrap().0, "Proyectos/La tienda");
        assert_eq!((a.carpeta_de(&p).as_deref(), a.visibles(Some(&p)).len()), (Some("La tienda"), 1));
        assert!(a.mover_a("Proyectos/La tienda", "Persona").is_err());
        assert!(a.mover_a("Proyectos/La tienda/Precios.md", "Proyectos").is_err() && a.copiar(&k.ruta.replace("tienda", "La tienda"), "Proyectos").is_err());
        // Y lo que guardó un agente se puede deshacer aunque cambiara de sitio.
        a.deshacer(&k.id).unwrap();
        assert!(a.notas().is_empty());
        for r in ["../x", "Persona/../..", ".oculta", ""] { assert!(a.sitio(r).is_err(), "{r}"); }
        #[cfg(unix)] {
            std::os::unix::fs::symlink(&d, a.raiz.join("Skills/fuera")).unwrap();
            assert!(a.mover_a("Skills/fuera", "Persona").is_err() && a.nueva("Skills/fuera", "x", "", "").is_err() && a.nueva_carpeta("Skills/fuera", "x").is_err());
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn se_reescribe_sin_perder_nada() {
        let d = carpeta("reescribe");
        let a = abre(&d);
        escribe(&a, "Persona/Ñu.md", "\u{feff}---\r\ntags: [uno]\r\nresumen: \"viejo\"\r\n---\r\n\r\nHola\r\n");
        let v = |r: &str| nota::version(&lee(&a, r));
        let n = a.reescribir("Persona/Ñu.md", &v("Persona/Ñu.md"), "nuevo «día»", "Hola\n\nmañana").unwrap();
        assert_eq!(lee(&a, "Persona/Ñu.md"), format!("\u{feff}---\r\ntags: [uno]\r\nresumen: \"nuevo «día»\"\r\nactualizada: {}\r\n---\r\n\r\nHola\r\n\r\nmañana\r\n", hoy()));
        // Otro la cambió: no se pisa.
        escribe(&a, "Persona/Ñu.md", "de otro");
        assert_eq!(a.reescribir("Persona/Ñu.md", &n, "", "mío"), Err(Falla::Cambio));
        assert_eq!(lee(&a, "Persona/Ñu.md"), "de otro");
        // Sin propiedades sigue sin ellas, salvo que se le ponga un resumen.
        a.reescribir("Persona/Ñu.md", &v("Persona/Ñu.md"), "", "solo texto").unwrap();
        assert_eq!(lee(&a, "Persona/Ñu.md"), "solo texto\n");
        assert_eq!(a.reescribir("Persona/Nada.md", "x", "", ""), Err(Falla::NoEsta));
        // Un nombre ocupado o imposible no hace perder la nota.
        assert_eq!(a.nueva("Persona", "ñu", "", "otra").unwrap(), "Persona/ñu 2.md");
        assert_eq!(a.nueva("Persona", "a/b", "", "x").unwrap(), "Persona/a b.md");
        assert_eq!((a.nueva("", "", "", "x").unwrap(), a.copiar("Persona/a b.md", "Persona").unwrap()), ("Sin título.md".into(), "Persona/a b 2.md".into()));
        std::fs::remove_dir_all(d).unwrap();
    }
}
