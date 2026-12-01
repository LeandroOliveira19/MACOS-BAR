//! Estado gravado antes de mexer no sistema, para o poder repor (mesmo depois de um crash).

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::geom::Rect;

#[derive(Serialize, Deserialize, Debug, PartialEq, Default, Clone)]
pub struct Estado {
    pub barra_escondida: bool,
    /// Área de trabalho de cada ecrã antes de começarmos (id do ecrã, área).
    pub areas_originais: Vec<(String, Rect)>,
    pub pid_principal: u32,
}

pub fn caminho_estado() -> PathBuf {
    crate::medicoes::pasta_local().join("estado.json")
}

/// Grava num ficheiro temporário e renomeia (nunca deixa um estado meio escrito).
pub fn guardar(e: &Estado, caminho: &Path) -> io::Result<()> {
    let tmp = caminho.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(e)?)?;
    std::fs::rename(&tmp, caminho)
}

pub fn carregar(caminho: &Path) -> io::Result<Estado> {
    let bytes = std::fs::read(caminho)?;
    serde_json::from_slice(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_e_volta() {
        let p = std::env::temp_dir().join("macshell-teste-estado.json");
        let e = Estado {
            barra_escondida: true,
            areas_originais: vec![("A".into(), Rect { left: 0, top: 0, right: 10, bottom: 9 })],
            pid_principal: 42,
        };
        guardar(&e, &p).unwrap();
        assert_eq!(carregar(&p).unwrap(), e);
    }

    #[test]
    fn ficheiro_estragado_da_erro_sem_panico() {
        let p = std::env::temp_dir().join("macshell-teste-estado-mau.json");
        std::fs::write(&p, b"{nao e json").unwrap();
        assert!(carregar(&p).is_err());
    }
}
