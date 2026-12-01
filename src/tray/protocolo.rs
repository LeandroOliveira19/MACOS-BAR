//! Descodificar as mensagens WM_COPYDATA que as apps enviam à área de notificação (Shell_TrayWnd).
//!
//! dwData = 1 (ícone): `u32 assinatura (0x34753423)`, `u32 NIM_*`, depois `NOTIFYICONDATAW` com os
//! campos de handle em 32 bits (igual para apps de 32 e 64 bits):
//!
//! | offset | campo |
//! |---|---|
//! | 8 | cbSize |
//! | 12 | hWnd (u32) |
//! | 16 | uID |
//! | 20 | uFlags |
//! | 24 | uCallbackMessage |
//! | 28 | hIcon (u32) |
//! | 32 | szTip [u16;128] |
//! | 288 | dwState |
//! | 292 | dwStateMask |
//! | 296 | szInfo [u16;256] |
//! | 808 | uVersion / uTimeout |
//! | 812 | szInfoTitle [u16;64] |
//! | 940 | dwInfoFlags |
//! | 944 | guidItem [u8;16] |
//! | 960 | hBalloonIcon (u32) |
//!
//! dwData = 0: mensagem de AppBar (reencaminhar intacta). dwData = 3: posição de um ícone.

pub const ASSINATURA: u32 = 0x3475_3423;

pub const NIF_MESSAGE: u32 = 0x1;
pub const NIF_ICON: u32 = 0x2;
pub const NIF_TIP: u32 = 0x4;
pub const NIF_STATE: u32 = 0x8;
pub const NIF_GUID: u32 = 0x20;
pub const NIS_HIDDEN: u32 = 0x1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    Add,
    Modify,
    Delete,
    SetFocus,
    SetVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DadosIcone {
    pub hwnd: u32,
    pub uid: u32,
    pub flags: u32,
    pub callback_msg: u32,
    pub hicon: u32,
    pub tip: String,
    pub version: u32,
    pub guid: Option<[u8; 16]>,
    pub estado: u32,
    pub mascara_estado: u32,
}

#[derive(Debug, PartialEq)]
pub enum MsgTray {
    Icone { cmd: Cmd, dados: DadosIcone },
    AppBar(Vec<u8>),
    PosicaoIcone { hwnd: u32, uid: u32 },
    Outro(usize),
}

#[derive(Debug, PartialEq)]
pub enum ErroTray {
    Curto,
    Assinatura(u32),
    Comando(u32),
}

fn u32_em(b: &[u8], o: usize) -> u32 {
    b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).unwrap_or(0)
}

/// Texto UTF-16 terminado em zero, limitado a `max` caracteres e ao que existir nos bytes.
fn texto_em(b: &[u8], o: usize, max: usize) -> String {
    let fim = (o + max * 2).min(b.len());
    if o >= fim {
        return String::new();
    }
    let v: Vec<u16> = b[o..fim].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&v)
}

pub fn descodificar(dw_data: usize, bytes: &[u8]) -> Result<MsgTray, ErroTray> {
    match dw_data {
        0 => Ok(MsgTray::AppBar(bytes.to_vec())),
        3 => {
            // NOTIFYICONIDENTIFIER: assinatura, msg, cbSize, hWnd, uID, guid.
            if bytes.len() < 20 {
                return Err(ErroTray::Curto);
            }
            Ok(MsgTray::PosicaoIcone { hwnd: u32_em(bytes, 12), uid: u32_em(bytes, 16) })
        }
        1 => {
            // Mínimo: assinatura, comando e os 6 campos fixos até hIcon.
            if bytes.len() < 32 {
                return Err(ErroTray::Curto);
            }
            let assinatura = u32_em(bytes, 0);
            if assinatura != ASSINATURA {
                return Err(ErroTray::Assinatura(assinatura));
            }
            let cmd = match u32_em(bytes, 4) {
                0 => Cmd::Add,
                1 => Cmd::Modify,
                2 => Cmd::Delete,
                3 => Cmd::SetFocus,
                4 => Cmd::SetVersion,
                n => return Err(ErroTray::Comando(n)),
            };
            let flags = u32_em(bytes, 20);
            let guid = if flags & NIF_GUID != 0 && bytes.len() >= 960 {
                let mut g = [0u8; 16];
                g.copy_from_slice(&bytes[944..960]);
                Some(g)
            } else {
                None
            };
            let dados = DadosIcone {
                hwnd: u32_em(bytes, 12),
                uid: u32_em(bytes, 16),
                flags,
                callback_msg: u32_em(bytes, 24),
                hicon: u32_em(bytes, 28),
                tip: texto_em(bytes, 32, 128),
                estado: u32_em(bytes, 288),
                mascara_estado: u32_em(bytes, 292),
                // União uTimeout/uVersion: só é versão num NIM_SETVERSION.
                version: if cmd == Cmd::SetVersion { u32_em(bytes, 808) } else { 0 },
                guid,
            };
            Ok(MsgTray::Icone { cmd, dados })
        }
        n => Ok(MsgTray::Outro(n)),
    }
}

#[cfg(test)]
pub mod testes {
    use super::*;

    /// Monta uma mensagem dwData=1 completa (964 bytes), como o Shell_NotifyIcon a envia.
    pub fn montar(
        nim: u32, hwnd: u32, uid: u32, flags: u32, cb: u32, hicon: u32, tip: &str, version: u32,
    ) -> Vec<u8> {
        let mut b = vec![0u8; 964];
        let mut p = |o: usize, v: u32| b[o..o + 4].copy_from_slice(&v.to_le_bytes());
        p(0, ASSINATURA);
        p(4, nim);
        p(8, 956);
        p(12, hwnd);
        p(16, uid);
        p(20, flags);
        p(24, cb);
        p(28, hicon);
        p(808, version);
        for (i, c) in tip.encode_utf16().enumerate() {
            b[32 + i * 2..34 + i * 2].copy_from_slice(&c.to_le_bytes());
        }
        b
    }

    #[test]
    fn assinatura_errada() {
        let mut b = montar(0, 1, 1, 0, 0, 0, "", 0);
        b[0] = 0;
        assert!(matches!(descodificar(1, &b), Err(ErroTray::Assinatura(_))));
    }

    #[test]
    fn add_com_tooltip() {
        let b = montar(0, 0x1234, 7, 0x7, 0x8001, 0x55, "Steam", 0);
        match descodificar(1, &b).unwrap() {
            MsgTray::Icone { cmd: Cmd::Add, dados } => {
                assert_eq!((dados.hwnd, dados.uid, dados.callback_msg, dados.hicon), (0x1234, 7, 0x8001, 0x55));
                assert_eq!(dados.tip, "Steam");
                assert_eq!(dados.guid, None);
            }
            outro => panic!("{outro:?}"),
        }
    }

    #[test]
    fn appbar_passa_intacta() {
        assert!(matches!(descodificar(0, &[1, 2, 3]).unwrap(), MsgTray::AppBar(v) if v == vec![1, 2, 3]));
    }

    #[test]
    fn versao_e_guid() {
        let mut b = montar(4, 9, 1, NIF_GUID, 0, 0, "", 4);
        b[944..960].copy_from_slice(&[7u8; 16]);
        match descodificar(1, &b).unwrap() {
            MsgTray::Icone { cmd: Cmd::SetVersion, dados } => {
                assert_eq!(dados.version, 4);
                assert_eq!(dados.guid, Some([7u8; 16]));
            }
            outro => panic!("{outro:?}"),
        }
    }

    #[test]
    fn estrutura_antiga_curta_e_aceite() {
        // NOTIFYICONDATA da era Windows 2000 (sem szInfo, uVersion, guid): até ao fim de szTip.
        let b = montar(0, 5, 2, NIF_ICON, 0, 0x77, "Velha", 0);
        match descodificar(1, &b[..288]).unwrap() {
            MsgTray::Icone { dados, .. } => assert_eq!((dados.hicon, dados.tip.as_str(), dados.version), (0x77, "Velha", 0)),
            outro => panic!("{outro:?}"),
        }
    }

    #[test]
    fn timeout_do_balao_nao_e_versao() {
        // Offset 808 é uma união uTimeout/uVersion: num NIM_ADD com balão traz o tempo (10000 ms).
        let b = montar(0, 1, 1, 0x10, 0, 0, "", 10000);
        match descodificar(1, &b).unwrap() {
            MsgTray::Icone { dados, .. } => assert_eq!(dados.version, 0),
            outro => panic!("{outro:?}"),
        }
    }

    #[test]
    fn demasiado_curto_e_erro() {
        assert_eq!(descodificar(1, &[0u8; 20]), Err(ErroTray::Curto));
    }
}
