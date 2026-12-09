//! Chaves e senhas digitadas na interface (D17, D32, D47).
//!
//! O texto é lido do campo direto para um `Zeroizing<String>` — apagado da memória
//! quando sai de escopo — sem cópias intermediárias, e o campo é esvaziado depois do
//! uso. Nada disso vai para logs, preferências ou disco.

use gpui_kit::component::input::InputState;
use gpui_kit::{App, AppContext as _, Context, Entity, Window};
use zeroize::Zeroizing;

/// Senhas mais curtas que isto recebem aviso (D17).
pub const SENHA_LONGA: usize = 16;

/// Um campo de segredo: mascarado, sem ir para a área de transferência.
pub fn campo<T: 'static>(
    placeholder: impl Into<gpui_kit::SharedString>,
    window: &mut Window,
    cx: &mut Context<T>,
) -> Entity<InputState> {
    let placeholder = placeholder.into();
    cx.new(|cx| {
        InputState::new(window, cx)
            .masked(true)
            .placeholder(placeholder)
    })
}

/// O texto do campo, exatamente como digitado (como na linha de comando, a senha não é
/// aparada; na chave, o núcleo ignora espaços e hífens), numa área apagada ao sair de
/// escopo.
pub fn ler(campo: &Entity<InputState>, cx: &App) -> Zeroizing<String> {
    let texto = campo.read(cx).text();
    // Capacidade exata: o `String` não realoca (e não deixa cópias para trás).
    let mut s = Zeroizing::new(String::with_capacity(texto.len()));
    for pedaco in texto.chunks() {
        s.push_str(pedaco);
    }
    s
}

/// Quantos caracteres o campo tem (para o aviso de senha curta), sem copiar o texto.
pub fn caracteres(campo: &Entity<InputState>, cx: &App) -> usize {
    campo
        .read(cx)
        .text()
        .chunks()
        .map(|p| p.chars().count())
        .sum()
}

/// Esvazia o campo depois do uso.
pub fn apagar<T: 'static>(campo: &Entity<InputState>, window: &mut Window, cx: &mut Context<T>) {
    campo.update(cx, |s, cx| s.set_value("", window, cx));
}
