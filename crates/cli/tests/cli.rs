//! Teste de fumaça de ponta a ponta da linha de comando.

use std::fs;

use assert_cmd::Command;
use tempfile::TempDir;

#[test]
fn executar_uma_receita_de_ponta_a_ponta() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("dados.csv"),
        "nome;cpf\r\nAna Lu;123.456.789-09\r\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("receita.toml"),
        "versao = 1\n[[colunas]]\nnome = \"nome\"\ntecnica = \"redacao\"\n",
    )
    .unwrap();

    Command::cargo_bin("pii-veil")
        .unwrap()
        .current_dir(dir.path())
        .args(["executar", "--receita", "receita.toml", "dados.csv"])
        .assert()
        .success();

    assert_eq!(
        fs::read_to_string(dir.path().join("dados_tratado.csv")).unwrap(),
        "nome;cpf\r\n*** **;123.456.789-09\r\n"
    );
    assert!(dir.path().join("dados_tratado.relatorio.md").exists());
}

#[test]
fn erro_e_reportado_sem_valores_e_com_codigo_de_falha() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("dados.csv"), "nome\nZuleica\n").unwrap();
    fs::write(
        dir.path().join("receita.toml"),
        "versao = 1\n[[colunas]]\nnome = \"inexistente\"\ntecnica = \"redacao\"\n",
    )
    .unwrap();

    let saida = Command::cargo_bin("pii-veil")
        .unwrap()
        .current_dir(dir.path())
        .args(["executar", "-r", "receita.toml", "dados.csv"])
        .assert()
        .failure()
        .get_output()
        .clone();
    let stderr = String::from_utf8(saida.stderr).unwrap();
    assert!(stderr.contains("inexistente"), "{stderr}");
    assert!(!stderr.contains("Zuleica"), "{stderr}");
}

#[test]
fn inspecionar_mostra_suspeitas_sem_valores() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("dados.csv"),
        "nome;cpf;status\nZuleica Lima;123.456.789-09;ok\n",
    )
    .unwrap();

    let saida = Command::cargo_bin("pii-veil")
        .unwrap()
        .current_dir(dir.path())
        .args(["inspecionar", "dados.csv"])
        .assert()
        .success()
        .get_output()
        .clone();
    let stdout = String::from_utf8(saida.stdout).unwrap();
    assert!(stdout.contains("CPF (nome + conteúdo)"), "{stdout}");
    assert!(stdout.contains("2 coluna(s) suspeita(s)"), "{stdout}");
    for segredo in ["Zuleica", "123.456.789-09"] {
        assert!(!stdout.contains(segredo), "{stdout}");
    }
}
