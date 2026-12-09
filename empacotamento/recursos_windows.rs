//! Ícone e informações de versão embutidos nos `.exe` do Windows (issue #14, D57).
//!
//! Incluído pelo `build.rs` do app e da linha de comando. Gera um `.rc` em `OUT_DIR`
//! com a versão do `Cargo.toml` do pacote e o compila com `embed-resource`. O ícone de
//! id 1 é também o que o GPUI carrega para a janela.

use std::path::PathBuf;
use std::{env, fs};

pub fn embutir(descricao: &str, nome_do_exe: &str) {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../empacotamento/recursos_windows.rs");
    let raiz = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let icone = raiz.join("../../empacotamento/pii-veil.ico");
    println!("cargo:rerun-if-changed={}", icone.display());

    let versao = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let numeros = ["MAJOR", "MINOR", "PATCH"]
        .map(|p| env::var(format!("CARGO_PKG_VERSION_{p}")).expect("versão do pacote"))
        .join(",");
    let icone = icone.display().to_string().replace('\\', "\\\\");
    let nome = nome_do_exe.trim_end_matches(".exe");

    // Constantes numéricas no lugar de winver.h: VOS_NT_WINDOWS32 = 0x40004, VFT_APP = 1.
    // Idioma 0x0416 (português do Brasil), página de código 1200 (Unicode).
    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{icone}"
1 VERSIONINFO
FILEVERSION {numeros},0
PRODUCTVERSION {numeros},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "041604B0"
    BEGIN
      VALUE "FileDescription", "{descricao}"
      VALUE "FileVersion", "{versao}"
      VALUE "InternalName", "{nome}"
      VALUE "OriginalFilename", "{nome_do_exe}"
      VALUE "ProductName", "pii-veil"
      VALUE "ProductVersion", "{versao}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0416, 1200
  END
END
"#
    );
    let saida = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("pii-veil.rc");
    fs::write(&saida, rc).expect("gravar o .rc");
    embed_resource::compile(&saida, embed_resource::NONE)
        .manifest_required()
        .expect("compilar os recursos do Windows (rc.exe do Windows SDK)");
}
