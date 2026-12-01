//! Em que ecrã está a Dock: muda quando o rato fica na margem inferior de outro ecrã ≥ 250 ms.

use std::time::{Duration, Instant};

pub const ESPERA: Duration = Duration::from_millis(250);

#[derive(Debug)]
pub struct LugarDock {
    pub atual: String,
    entrada: Option<(String, Instant)>,
}

impl LugarDock {
    pub fn new(primario: &str) -> Self {
        LugarDock { atual: primario.to_string(), entrada: None }
    }

    /// O rato está na margem inferior de `monitor`. Devolve o novo ecrã se a Dock deve mudar.
    pub fn rato_na_margem(&mut self, monitor: &str, agora: Instant) -> Option<String> {
        if monitor == self.atual {
            self.entrada = None;
            return None;
        }
        match &self.entrada {
            Some((m, desde)) if m == monitor => {
                if agora.duration_since(*desde) >= ESPERA {
                    self.atual = monitor.to_string();
                    self.entrada = None;
                    Some(self.atual.clone())
                } else {
                    None
                }
            }
            _ => {
                self.entrada = Some((monitor.to_string(), agora));
                None
            }
        }
    }

    pub fn rato_saiu(&mut self) {
        self.entrada = None;
    }

    pub fn monitor_removido(&mut self, id: &str, primario: &str) {
        if self.atual == id {
            self.atual = primario.to_string();
        }
        if self.entrada.as_ref().is_some_and(|(m, _)| m == id) {
            self.entrada = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muda_so_depois_de_250ms() {
        let t0 = Instant::now();
        let mut l = LugarDock::new("A");
        assert_eq!(l.rato_na_margem("B", t0), None);
        assert_eq!(l.rato_na_margem("B", t0 + Duration::from_millis(200)), None);
        assert_eq!(l.rato_na_margem("B", t0 + Duration::from_millis(260)), Some("B".into()));
        assert_eq!(l.atual, "B");
    }

    #[test]
    fn sair_reinicia_contagem() {
        let t0 = Instant::now();
        let mut l = LugarDock::new("A");
        l.rato_na_margem("B", t0);
        l.rato_saiu();
        assert_eq!(l.rato_na_margem("B", t0 + Duration::from_millis(300)), None);
    }

    #[test]
    fn margem_do_ecra_atual_nao_muda_nada() {
        let t0 = Instant::now();
        let mut l = LugarDock::new("A");
        l.rato_na_margem("A", t0);
        assert_eq!(l.rato_na_margem("A", t0 + Duration::from_millis(500)), None);
    }

    #[test]
    fn trocar_de_margem_reinicia_contagem() {
        let t0 = Instant::now();
        let mut l = LugarDock::new("A");
        l.rato_na_margem("B", t0);
        assert_eq!(l.rato_na_margem("C", t0 + Duration::from_millis(300)), None);
        assert_eq!(l.rato_na_margem("C", t0 + Duration::from_millis(560)), Some("C".into()));
    }

    #[test]
    fn monitor_removido_volta_ao_primario() {
        let mut l = LugarDock::new("A");
        l.atual = "B".into();
        l.monitor_removido("B", "A");
        assert_eq!(l.atual, "A");
        l.monitor_removido("C", "A");
        assert_eq!(l.atual, "A");
    }
}
