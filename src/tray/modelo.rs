//! Lista de ícones da área de notificação.

use super::protocolo::{Cmd, DadosIcone, NIF_ICON, NIF_MESSAGE, NIF_STATE, NIF_TIP, NIS_HIDDEN};

#[derive(Default, Debug)]
pub struct ListaTray {
    icones: Vec<DadosIcone>,
}

/// Mesmo ícone: pelo GUID se o comando o trouxer, senão por (janela, id).
fn mesmo(a: &DadosIcone, d: &DadosIcone) -> bool {
    match d.guid {
        Some(g) => a.guid == Some(g),
        None => a.hwnd == d.hwnd && a.uid == d.uid,
    }
}

/// Copia para `a` só os campos indicados nas flags de `d`.
fn fundir(a: &mut DadosIcone, d: &DadosIcone) {
    if d.flags & NIF_MESSAGE != 0 {
        a.callback_msg = d.callback_msg;
    }
    if d.flags & NIF_ICON != 0 {
        a.hicon = d.hicon;
    }
    if d.flags & NIF_TIP != 0 {
        a.tip = d.tip.clone();
    }
    if d.flags & NIF_STATE != 0 {
        a.estado = (a.estado & !d.mascara_estado) | (d.estado & d.mascara_estado);
    }
    a.flags |= d.flags;
}

impl ListaTray {
    /// Aplica um comando NIM_*. Devolve se a lista pode ter mudado.
    pub fn aplicar(&mut self, cmd: Cmd, d: DadosIcone) -> bool {
        let pos = self.icones.iter().position(|a| mesmo(a, &d));
        match (cmd, pos) {
            (Cmd::Add, Some(i)) | (Cmd::Modify, Some(i)) => {
                fundir(&mut self.icones[i], &d);
                true
            }
            (Cmd::Add, None) => {
                let mut novo = DadosIcone { estado: 0, ..d.clone() };
                if d.flags & NIF_STATE != 0 {
                    novo.estado = d.estado & d.mascara_estado;
                }
                self.icones.push(novo);
                true
            }
            (Cmd::Delete, Some(i)) => {
                self.icones.remove(i);
                true
            }
            (Cmd::SetVersion, Some(i)) => {
                self.icones[i].version = d.version;
                false
            }
            _ => false,
        }
    }

    pub fn visiveis(&self) -> Vec<&DadosIcone> {
        self.icones.iter().filter(|a| a.estado & NIS_HIDDEN == 0).collect()
    }

    pub fn remover_janela_morta(&mut self, hwnd: u32) {
        self.icones.retain(|a| a.hwnd != hwnd);
    }

    pub fn todos(&self) -> &[DadosIcone] {
        &self.icones
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tray::protocolo::{NIF_ICON, NIF_STATE, NIF_TIP, NIS_HIDDEN};

    fn d(hwnd: u32, uid: u32, flags: u32, hicon: u32, tip: &str) -> DadosIcone {
        DadosIcone { hwnd, uid, flags, hicon, tip: tip.into(), ..Default::default() }
    }

    #[test]
    fn modify_so_muda_campos_das_flags() {
        let mut l = ListaTray::default();
        l.aplicar(Cmd::Add, d(1, 1, 0x7, 0x55, "A"));
        l.aplicar(Cmd::Modify, d(1, 1, NIF_TIP, 0x99, "B"));
        let v = l.visiveis();
        assert_eq!((v[0].hicon, v[0].tip.as_str()), (0x55, "B"));
    }

    #[test]
    fn delete_e_janela_morta() {
        let mut l = ListaTray::default();
        l.aplicar(Cmd::Add, d(1, 1, 7, 1, "A"));
        l.aplicar(Cmd::Add, d(2, 1, 7, 1, "B"));
        l.aplicar(Cmd::Delete, d(1, 1, 0, 0, ""));
        l.remover_janela_morta(2);
        assert!(l.visiveis().is_empty());
    }

    #[test]
    fn add_repetido_nao_duplica() {
        let mut l = ListaTray::default();
        l.aplicar(Cmd::Add, d(1, 1, 7, 1, "A"));
        l.aplicar(Cmd::Add, d(1, 1, NIF_ICON, 2, ""));
        assert_eq!(l.todos().len(), 1);
        assert_eq!((l.todos()[0].hicon, l.todos()[0].tip.as_str()), (2, "A"));
    }

    #[test]
    fn guid_identifica_mesmo_com_hwnd_diferente() {
        let mut l = ListaTray::default();
        let mut a = d(1, 1, 7, 1, "A");
        a.guid = Some([3; 16]);
        l.aplicar(Cmd::Add, a);
        let mut b = d(9, 9, NIF_TIP, 0, "B");
        b.guid = Some([3; 16]);
        l.aplicar(Cmd::Modify, b);
        assert_eq!(l.todos().len(), 1);
        assert_eq!(l.todos()[0].tip, "B");
    }

    #[test]
    fn estado_escondido() {
        let mut l = ListaTray::default();
        l.aplicar(Cmd::Add, d(1, 1, 7, 1, "A"));
        let mut m = d(1, 1, NIF_STATE, 0, "");
        m.estado = NIS_HIDDEN;
        m.mascara_estado = NIS_HIDDEN;
        l.aplicar(Cmd::Modify, m);
        assert!(l.visiveis().is_empty());
        assert_eq!(l.todos().len(), 1);
    }

    #[test]
    fn set_version_guarda_versao() {
        let mut l = ListaTray::default();
        l.aplicar(Cmd::Add, d(1, 1, 7, 1, "A"));
        let mut v = d(1, 1, 0, 0, "");
        v.version = 4;
        l.aplicar(Cmd::SetVersion, v);
        assert_eq!(l.todos()[0].version, 4);
    }

    #[test]
    fn modify_de_icone_desconhecido_e_ignorado() {
        let mut l = ListaTray::default();
        assert!(!l.aplicar(Cmd::Modify, d(5, 5, NIF_TIP, 0, "X")));
        assert!(l.todos().is_empty());
    }
}
