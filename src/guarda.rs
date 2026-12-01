//! Decisão do vigilante: quando repor a barra de tarefas do Windows.

/// Falhas seguidas de resposta (verificação a cada 2 s, timeout 2 s) antes de repor.
pub const MAX_FALHAS: u32 = 3;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Acao {
    Nada,
    Repor,
}

/// Devolve a ação e o novo número de falhas seguidas.
pub fn decidir(processo_vivo: bool, respondeu: bool, falhas_seguidas: u32) -> (Acao, u32) {
    if !processo_vivo {
        return (Acao::Repor, falhas_seguidas);
    }
    if respondeu {
        return (Acao::Nada, 0);
    }
    let n = falhas_seguidas + 1;
    if n >= MAX_FALHAS {
        (Acao::Repor, n)
    } else {
        (Acao::Nada, n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn morto_repor_logo() {
        assert_eq!(decidir(false, false, 0).0, Acao::Repor);
    }

    #[test]
    fn tres_falhas_seguidas() {
        let (a, n) = decidir(true, false, 0);
        assert_eq!((a, n), (Acao::Nada, 1));
        let (a, n) = decidir(true, false, n);
        assert_eq!((a, n), (Acao::Nada, 2));
        assert_eq!(decidir(true, false, n).0, Acao::Repor);
    }

    #[test]
    fn resposta_zera() {
        assert_eq!(decidir(true, true, 2), (Acao::Nada, 0));
    }
}
