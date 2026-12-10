//! A chave gerada na área de transferência (D17, D32): copiada fora do histórico da
//! área de transferência do Windows e da sincronização na nuvem, e apagada depois — só
//! se ela ainda estiver lá.
//!
//! No Windows a cópia é feita direto pela API do sistema, que permite marcar o conteúdo
//! como "não guardar no histórico (Win+V) nem enviar à nuvem"; a cópia do GPUI não
//! marca. Em outros sistemas, usa a área de transferência do GPUI.

use gpui_kit::App;

/// Quanto tempo a chave fica na área de transferência.
pub const SEGUNDOS: u64 = 30;

/// Identifica a cópia feita, para apagá-la só se nada mais foi copiado depois.
pub struct Copia(Marca);

#[cfg(windows)]
type Marca = u32;
#[cfg(not(windows))]
type Marca = zeroize::Zeroizing<String>;

/// Copia o segredo. `None` se a área de transferência não pôde ser aberta.
pub fn copiar(texto: &str, cx: &mut App) -> Option<Copia> {
    #[cfg(windows)]
    {
        let _ = cx;
        windows::copiar(texto).map(Copia)
    }
    #[cfg(not(windows))]
    {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(texto.to_string()));
        Some(Copia(zeroize::Zeroizing::new(texto.to_string())))
    }
}

/// Apaga a área de transferência se ela ainda contém a cópia feita.
pub fn apagar_se_ainda(copia: &Copia, cx: &mut App) {
    #[cfg(windows)]
    {
        let _ = cx;
        windows::apagar_se_ainda(copia.0);
    }
    #[cfg(not(windows))]
    {
        // O conteúdo lido pode ser a chave: fica em memória apagada ao sair de escopo.
        let atual = cx
            .read_from_clipboard()
            .and_then(|c| c.text())
            .map(zeroize::Zeroizing::new);
        if atual.as_ref().map(|a| a.as_str()) == Some(copia.0.as_str()) {
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(String::new()));
        }
    }
}

#[cfg(windows)]
mod windows {
    use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard,
        RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
    };
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
    use zeroize::Zeroizing;

    /// Abre a área de transferência (outro programa pode estar com ela por instantes).
    struct Aberta;

    impl Aberta {
        fn abrir() -> Option<Aberta> {
            for _ in 0..10 {
                // SAFETY: chamada sem ponteiros; fechada no Drop.
                if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                    return Some(Aberta);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            None
        }
    }

    impl Drop for Aberta {
        fn drop(&mut self) {
            // SAFETY: a área de transferência foi aberta por este processo.
            unsafe { CloseClipboard() };
        }
    }

    fn formato(nome: &str) -> u32 {
        let largo: Vec<u16> = nome.encode_utf16().chain(Some(0)).collect();
        // SAFETY: `largo` termina em zero e vive durante a chamada.
        unsafe { RegisterClipboardFormatW(largo.as_ptr()) }
    }

    /// Entrega uma cópia dos bytes ao sistema. Se o sistema recusar, a memória é
    /// apagada e liberada.
    fn gravar(formato: u32, bytes: &[u8]) -> bool {
        if formato == 0 {
            return false;
        }
        // SAFETY: memória global do tamanho dos bytes; escrita só enquanto travada.
        unsafe {
            let memoria: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
            if memoria.is_null() {
                return false;
            }
            let destino = GlobalLock(memoria) as *mut u8;
            if destino.is_null() {
                GlobalFree(memoria);
                return false;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), destino, bytes.len());
            GlobalUnlock(memoria);
            if SetClipboardData(formato, memoria).is_null() {
                let destino = GlobalLock(memoria) as *mut u8;
                if !destino.is_null() {
                    std::ptr::write_bytes(destino, 0, bytes.len());
                    GlobalUnlock(memoria);
                }
                GlobalFree(memoria);
                return false;
            }
            true
        }
    }

    pub fn copiar(texto: &str) -> Option<u32> {
        let largo: Zeroizing<Vec<u16>> =
            Zeroizing::new(texto.encode_utf16().chain(Some(0)).collect());
        let bytes: Zeroizing<Vec<u8>> =
            Zeroizing::new(largo.iter().flat_map(|u| u.to_le_bytes()).collect());
        {
            let _aberta = Aberta::abrir()?;
            // SAFETY: a área de transferência está aberta por este processo.
            if unsafe { EmptyClipboard() } == 0 {
                return None;
            }
            // Fora do histórico (Win+V), da sincronização na nuvem e de monitores.
            let zero = 0u32.to_le_bytes();
            gravar(
                formato("ExcludeClipboardContentFromMonitorProcessing"),
                &zero,
            );
            gravar(formato("CanIncludeInClipboardHistory"), &zero);
            gravar(formato("CanUploadToCloudClipboard"), &zero);
            if !gravar(u32::from(CF_UNICODETEXT), &bytes) {
                return None;
            }
        }
        // SAFETY: sem argumentos.
        Some(unsafe { GetClipboardSequenceNumber() })
    }

    pub fn apagar_se_ainda(marca: u32) {
        // SAFETY: sem argumentos.
        if unsafe { GetClipboardSequenceNumber() } != marca {
            return;
        }
        if let Some(_aberta) = Aberta::abrir() {
            // SAFETY: a área de transferência está aberta por este processo.
            unsafe { EmptyClipboard() };
        }
    }
}
