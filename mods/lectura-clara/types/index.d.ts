export type Huella = string

declare module 'claude-code' {
  interface PluginState {
    'lectura-clara': { finales: Huella[]; colores: string; tema: string }
  }
}
