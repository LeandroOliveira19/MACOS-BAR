//! MacShell — protótipo da Fase 0 (interface estilo macOS para Windows 11).

pub mod dock_lugar;
pub mod estado;
pub mod janelas;
pub mod jogo;
pub mod geom;
pub mod guarda;
pub mod medicoes;
pub mod monitors;
pub mod taskbar;
pub mod tray {
    pub mod host;
    pub mod modelo;
    pub mod protocolo;
}
pub mod ui {
    pub mod barra;
    pub mod dock;
    pub mod janela;
}
