//! Cifragem reversível e irreversível + Reverter (D4, D5, D13, D17–D19, D35, D37).

use std::fs;
use std::path::PathBuf;

use pii_veil_nucleo::{
    ArquivoEntrada, Erro, ModoChave, Opcoes, Receita, Relatorio, Segredo, executar, inspecionar,
    reverter,
};
use proptest::prelude::*;
use tempfile::TempDir;
use zeroize::Zeroizing;

const DADOS: &str = "id;nome;cpf;matricula;cidade\r\n\
                     1000001;Maria da Silva Souza;123.456.789-09;4829173K;Campinas\r\n\
                     2000002;JOÃO PEREIRA;98765432100;1938475B;São Paulo\r\n\
                     3000003;\"José  Carlos, Jr.\";111.222.333-4;;Santos\r\n\
                     4000004;Beatriz Lima;321.654.987-00;0028461C;\r\n";

fn coluna(nome: &str, tecnica: &str, extra: &str) -> String {
    format!("[[colunas]]\nnome = \"{nome}\"\ntecnica = \"{tecnica}\"\n{extra}")
}

fn receita(colunas: &str) -> Receita {
    Receita::de_toml(&format!("versao = 1\n{colunas}")).unwrap()
}

fn opcoes(segredo: Segredo) -> Opcoes {
    Opcoes {
        segredo,
        ..Opcoes::default()
    }
}

fn chave(t: &str) -> Segredo {
    Segredo::Chave(Zeroizing::new(t.to_string()))
}

fn senha(t: &str) -> Segredo {
    Segredo::Senha(Zeroizing::new(t.to_string()))
}

struct Tratado {
    dir: TempDir,
    rel: Relatorio,
}

impl Tratado {
    fn saida(&self) -> PathBuf {
        self.rel.arquivos[0].saida.clone()
    }
    fn receita_gravada(&self) -> Receita {
        Receita::carregar(self.rel.receita.as_ref().unwrap()).unwrap()
    }
}

fn tratar(conteudo: &str, colunas: &str, segredo: Segredo) -> Tratado {
    let dir = TempDir::new().unwrap();
    let original = dir.path().join("dados.csv");
    fs::write(&original, conteudo).unwrap();
    let rel = executar(
        &receita(colunas),
        &[ArquivoEntrada::new(&original)],
        &opcoes(segredo),
    )
    .unwrap();
    Tratado { dir, rel }
}

fn reverter_em(t: &Tratado, segredo: Segredo) -> Result<String, Erro> {
    let rel = reverter(
        &t.receita_gravada(),
        &[ArquivoEntrada::new(t.saida())],
        &opcoes(segredo),
    )?;
    Ok(fs::read_to_string(&rel.arquivos[0].saida).unwrap())
}

fn colunas_cifradas() -> String {
    coluna("nome", "cifra_reversivel", "")
        + &coluna("cpf", "cifra_reversivel", "")
        + &coluna("matricula", "cifra_reversivel", "")
        + &coluna("id", "cifra_reversivel", "")
}

// ------------------------------------------------------------------ ida e volta

#[test]
fn relatorio_traz_a_secao_cifra_usada_sem_o_segredo() {
    // A interface salva a receita de novo depois de executar ("Salvar receita como…"):
    // ela precisa da mesma seção [cifra] gravada ao lado da saída, para reverter.
    for segredo in [Segredo::GerarChave, senha("uma senha bem longa e boa")] {
        let t = tratar(DADOS, &colunas_cifradas(), segredo);
        let cifra = t.rel.cifra.clone().expect("seção [cifra]");
        assert_eq!(Some(cifra.clone()), t.receita_gravada().cifra);
        assert!(!cifra.verificador.is_empty());
        if let Some(gerada) = &t.rel.chave_gerada {
            assert!(!format!("{cifra:?}").contains(gerada.texto()));
        }
    }
    // Sem cifragem reversível, não há seção [cifra].
    let t = tratar(DADOS, &coluna("nome", "redacao", ""), Segredo::GerarChave);
    assert_eq!(t.rel.cifra, None);
}

#[test]
fn executar_e_reverter_com_chave_gerada_devolve_o_original_exato() {
    let t = tratar(DADOS, &colunas_cifradas(), Segredo::GerarChave);
    let tratado = fs::read_to_string(t.saida()).unwrap();
    assert_ne!(tratado, DADOS);
    // A cidade (não tratada) e a estrutura ficam iguais.
    assert_eq!(tratado.lines().count(), DADOS.lines().count());
    assert!(tratado.contains(";Campinas\r\n") && tratado.contains(";São Paulo\r\n"));

    let texto = t
        .rel
        .chave_gerada
        .as_ref()
        .expect("chave gerada")
        .texto()
        .to_string();
    let restaurado = reverter_em(&t, chave(&texto)).unwrap();
    assert_eq!(restaurado, DADOS);
    assert!(t.dir.path().join("dados_restaurado.csv").exists());
}

#[test]
fn executar_e_reverter_com_senha() {
    let t = tratar(
        DADOS,
        &colunas_cifradas(),
        senha("uma senha longa e difícil"),
    );
    assert!(t.rel.chave_gerada.is_none());
    let gravada = t.receita_gravada();
    let cifra = gravada.cifra.as_ref().unwrap();
    assert_eq!(cifra.modo, ModoChave::Senha);
    assert!(cifra.sal.is_some());
    assert_eq!(
        reverter_em(&t, senha("uma senha longa e difícil")).unwrap(),
        DADOS
    );
}

#[test]
fn chave_ou_senha_errada_e_recusada_sem_gravar_nada() {
    let t = tratar(DADOS, &colunas_cifradas(), Segredo::GerarChave);
    let outra = "00000000-00000000-00000000-00000000-00000000-00000000-00000000-00000000";
    assert!(matches!(
        reverter_em(&t, chave(outra)),
        Err(Erro::SegredoIncorreto)
    ));
    assert!(matches!(
        reverter_em(&t, chave("123")),
        Err(Erro::ChaveInvalida)
    ));
    assert!(matches!(
        reverter_em(&t, Segredo::GerarChave),
        Err(Erro::SegredoAusente)
    ));
    assert!(matches!(
        reverter_em(&t, senha("x")),
        Err(Erro::ModoDeSegredo { .. })
    ));
    assert!(!t.dir.path().join("dados_restaurado.csv").exists());

    let s = tratar(DADOS, &colunas_cifradas(), senha("certa"));
    assert!(matches!(
        reverter_em(&s, senha("errada")),
        Err(Erro::SegredoIncorreto)
    ));
    assert!(matches!(reverter_em(&s, senha("")), Err(Erro::SenhaVazia)));
}

#[test]
fn receita_sem_cifra_nao_reverte() {
    let t = tratar(DADOS, &colunas_cifradas(), Segredo::GerarChave);
    let r = reverter(
        &receita(&colunas_cifradas()),
        &[ArquivoEntrada::new(t.saida())],
        &opcoes(senha("x")),
    );
    assert!(matches!(r, Err(Erro::ReceitaSemCifra)));
}

// ------------------------------------------------------------------ a chave nunca é gravada

#[test]
fn a_chave_nao_aparece_em_nenhum_arquivo_nem_no_debug() {
    let t = tratar(DADOS, &colunas_cifradas(), Segredo::GerarChave);
    let texto = t.rel.chave_gerada.as_ref().unwrap().texto().to_string();
    let sem_hifen = texto.replace('-', "");
    for entrada in fs::read_dir(t.dir.path()).unwrap() {
        let conteudo = fs::read_to_string(entrada.unwrap().path())
            .unwrap()
            .to_uppercase();
        assert!(!conteudo.contains(&texto) && !conteudo.contains(&sem_hifen));
    }
    let depurado = format!("{:?}", t.rel);
    assert!(!depurado.contains(&texto) && !depurado.contains(&sem_hifen));
    assert!(format!("{:?}", senha("segredo123")).contains("***"));
    assert!(!format!("{:?}", senha("segredo123")).contains("segredo123"));
}

// ------------------------------------------------------------------ forma e consistência

#[test]
fn forma_preservada_e_inteiros_continuam_inteiros() {
    let t = tratar(DADOS, &colunas_cifradas(), Segredo::GerarChave);
    let tratado = fs::read_to_string(t.saida()).unwrap();
    let linhas: Vec<&str> = tratado.lines().skip(1).collect();
    let originais: Vec<&str> = DADOS.lines().skip(1).collect();
    for (o, n) in originais.iter().zip(&linhas) {
        assert_eq!(o.chars().count(), n.chars().count(), "{o} → {n}");
        for (a, b) in o.chars().zip(n.chars()) {
            assert_eq!(a.is_ascii_digit(), b.is_ascii_digit(), "{o} → {n}");
            assert_eq!(a.is_uppercase(), b.is_uppercase(), "{o} → {n}");
            if !a.is_alphanumeric() {
                assert_eq!(a, b, "{o} → {n}");
            }
        }
        let id = n.split(';').next().unwrap();
        assert!(!id.starts_with('0'), "{id}");
    }
}

#[test]
fn colunas_ligadas_entre_arquivos_e_entre_execucoes() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.csv");
    let b = dir.path().join("b.csv");
    fs::write(&a, "cpf\n123.456.789-09\n").unwrap();
    fs::write(&b, "cpf_paciente\n123.456.789-09\n").unwrap();
    let colunas =
        coluna("cpf", "cifra_reversivel", "") + &coluna("cpf_paciente", "cifra_reversivel", "");
    let rel = executar(
        &receita(&colunas),
        &[ArquivoEntrada::new(&a), ArquivoEntrada::new(&b)],
        &Opcoes::default(),
    )
    .unwrap();
    let sa = fs::read_to_string(&rel.arquivos[0].saida).unwrap();
    let sb = fs::read_to_string(&rel.arquivos[1].saida).unwrap();
    assert_eq!(sa.lines().nth(1), sb.lines().nth(1));

    // Mesma chave numa nova execução (pasta diferente) → mesmo resultado (D13).
    let outra = dir.path().join("nova");
    fs::create_dir(&outra).unwrap();
    let texto = rel.chave_gerada.as_ref().unwrap().texto().to_string();
    let rel2 = executar(
        &receita(&coluna("cpf", "cifra_reversivel", "")),
        &[ArquivoEntrada::new(&a)],
        &Opcoes {
            pasta_saida: Some(outra),
            segredo: chave(&texto),
            ..Opcoes::default()
        },
    )
    .unwrap();
    assert_eq!(fs::read_to_string(&rel2.arquivos[0].saida).unwrap(), sa);

    // Grupos diferentes → valores diferentes.
    let separadas = coluna("cpf", "cifra_reversivel", "grupo = \"a\"\n")
        + &coluna("cpf_paciente", "cifra_reversivel", "grupo = \"b\"\n");
    let rel3 = executar(
        &receita(&separadas),
        &[ArquivoEntrada::new(&a), ArquivoEntrada::new(&b)],
        &Opcoes {
            sobrescrever: true,
            ..Opcoes::default()
        },
    )
    .unwrap();
    let sa = fs::read_to_string(&rel3.arquivos[0].saida).unwrap();
    let sb = fs::read_to_string(&rel3.arquivos[1].saida).unwrap();
    assert_ne!(sa.lines().nth(1), sb.lines().nth(1));
}

// ------------------------------------------------------------------ irreversível

#[test]
fn cifragem_irreversivel_nao_volta_e_e_consistente_por_padrao() {
    let conteudo = "cpf;matricula\n123.456.789-09;4829173K\n123.456.789-09;4829173K\n987.654.321-00;1938475B\n";
    let colunas =
        coluna("cpf", "cifra_irreversivel", "") + &coluna("matricula", "cifra_reversivel", "");
    let t = tratar(conteudo, &colunas, Segredo::GerarChave);
    let tratado = fs::read_to_string(t.saida()).unwrap();
    let cpfs: Vec<&str> = tratado
        .lines()
        .skip(1)
        .map(|l| l.split(';').next().unwrap())
        .collect();
    assert_eq!(cpfs[0], cpfs[1]);
    assert_ne!(cpfs[0], "123.456.789-09");

    let texto = t.rel.chave_gerada.as_ref().unwrap().texto().to_string();
    let rel = reverter(
        &t.receita_gravada(),
        &[ArquivoEntrada::new(t.saida())],
        &opcoes(chave(&texto)),
    )
    .unwrap();
    assert_eq!(rel.arquivos[0].nao_recuperaveis, vec!["cpf".to_string()]);
    let restaurado = fs::read_to_string(&rel.arquivos[0].saida).unwrap();
    let linha: Vec<&str> = restaurado.lines().nth(1).unwrap().split(';').collect();
    assert_eq!(
        linha,
        [cpfs[0], "4829173K"],
        "cpf continua cifrado; matrícula volta"
    );
    assert!(
        fs::read_to_string(&rel.caminho)
            .unwrap()
            .contains("não recuperáveis")
    );

    let sem = tratar(
        conteudo,
        &coluna("cpf", "cifra_irreversivel", "consistente = false\n"),
        Segredo::GerarChave,
    );
    let s = fs::read_to_string(sem.saida()).unwrap();
    let c: Vec<&str> = s.lines().skip(1).collect();
    assert_ne!(c[0], c[1], "sem consistência, ocorrências independentes");
    assert!(
        sem.rel.chave_gerada.is_none(),
        "irreversível não gera chave"
    );
}

// ------------------------------------------------------------------ domínio mínimo (D19, D35)

#[test]
fn colunas_com_dominio_pequeno_sao_bloqueadas_e_inspecionar_avisa() {
    let conteudo = "sexo;nome\nF;Maria Souza\nM;João Lima\nF;Ana Dias\n";
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.csv");
    fs::write(&p, conteudo).unwrap();
    let r = executar(
        &receita(&coluna("sexo", "cifra_reversivel", "")),
        &[ArquivoEntrada::new(&p)],
        &Opcoes::default(),
    );
    assert!(matches!(r, Err(Erro::DominioPequeno { .. })), "{r:?}");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "nada gravado");

    let i = inspecionar(&[p]).unwrap();
    let bloqueada: Vec<bool> = i.arquivos[0]
        .colunas
        .iter()
        .map(|c| c.cifra_reversivel_bloqueada)
        .collect();
    assert_eq!(bloqueada, [true, false]);
}

#[test]
fn inspecionar_conta_os_valores_curtos_de_cada_coluna() {
    // "ana" (3 letras) e "F"/"M" têm menos de 1 milhão de possibilidades; nomes
    // completos não. Datas e decimais não se cifram: não há curtos a contar.
    let conteudo = "nome;sexo;valor;nascimento\n\
                    Maria Souza;F;10.5;1990-01-02\n\
                    ana;M;;1985-03-04\n\
                    ;F;7.25;\n\
                    Beatriz Costa;;1.0;2001-12-31\n";
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.csv");
    fs::write(&p, conteudo).unwrap();
    let i = inspecionar(&[p]).unwrap();
    let curtos: Vec<(usize, bool)> = i.arquivos[0]
        .colunas
        .iter()
        .map(|c| (c.valores_curtos, c.cifra_reversivel_bloqueada))
        .collect();
    assert_eq!(curtos, [(1, false), (3, true), (0, false), (0, false)]);
}

#[test]
fn valores_curtos_cifrados_ou_redigidos() {
    let conteudo = "nome\nMaria Souza\nJoão Pereira Lima\nana\nBeatriz Costa\n";
    let t = tratar(
        conteudo,
        &coluna("nome", "cifra_reversivel", ""),
        Segredo::GerarChave,
    );
    assert_eq!(t.rel.arquivos[0].colunas[0].curtos, 1);
    let md = fs::read_to_string(&t.rel.caminho).unwrap();
    assert!(md.contains("proteção fraca"), "{md}");
    let texto = t.rel.chave_gerada.as_ref().unwrap().texto().to_string();
    assert_eq!(reverter_em(&t, chave(&texto)).unwrap(), conteudo);

    let r = tratar(
        conteudo,
        &coluna("nome", "cifra_reversivel", "valores_curtos = \"redigir\"\n"),
        Segredo::GerarChave,
    );
    let tratado = fs::read_to_string(r.saida()).unwrap();
    assert_eq!(tratado.lines().nth(3), Some("***"));
    let texto = r.rel.chave_gerada.as_ref().unwrap().texto().to_string();
    let restaurado = reverter_em(&r, chave(&texto)).unwrap();
    assert_eq!(restaurado.lines().nth(3), Some("***"), "redigido não volta");
    assert_eq!(restaurado.lines().nth(1), Some("Maria Souza"));
    assert!(
        fs::read_to_string(&r.rel.caminho)
            .unwrap()
            .contains("redigidos")
    );
}

#[test]
fn configuracoes_invalidas() {
    let casos = [
        coluna("x", "cifra_reversivel", "consistente = false\n"),
        coluna("x", "cifra_reversivel", "tipo = \"decimal\"\n"),
        coluna(
            "x",
            "cifra_irreversivel",
            "consistente = false\ngrupo = \"g\"\n",
        ),
        coluna("x", "cifra_irreversivel", "valores_curtos = \"redigir\"\n"),
        coluna("x", "redacao", "valores_curtos = \"redigir\"\n"),
    ];
    for toml in casos {
        let dir = TempDir::new().unwrap();
        let p = dir.path().join("d.csv");
        fs::write(&p, "x\nZuleica Ximenes 123\n").unwrap();
        let r = executar(
            &receita(&toml),
            &[ArquivoEntrada::new(&p)],
            &Opcoes::default(),
        );
        let e = r.expect_err(&toml);
        assert!(!format!("{e} {e:?}").contains("Zuleica"));
    }
}

#[test]
fn reverter_sem_tratamento_reversivel_so_copia_e_lista() {
    let t = tratar(
        DADOS,
        &(colunas_cifradas() + &coluna("cidade", "redacao", "")),
        Segredo::GerarChave,
    );
    let texto = t.rel.chave_gerada.as_ref().unwrap().texto().to_string();
    let rel = reverter(
        &t.receita_gravada(),
        &[ArquivoEntrada::new(t.saida())],
        &opcoes(chave(&texto)),
    )
    .unwrap();
    assert!(rel.reversao);
    assert_eq!(rel.arquivos[0].nao_recuperaveis, vec!["cidade".to_string()]);
    let restaurado = fs::read_to_string(&rel.arquivos[0].saida).unwrap();
    assert!(restaurado.contains("1000001;Maria da Silva Souza;123.456.789-09;4829173K;********"));
}

// ------------------------------------------------------------------ propriedade

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Para valores arbitrários (letras com e sem acento, dígitos, pontuação), Executar →
    /// Reverter devolve exatamente o original, e cada posição mantém a sua classe.
    #[test]
    fn ida_e_volta_para_valores_arbitrarios(
        valores in prop::collection::vec("[a-zA-Z0-9áãçéõÁÇÉ .,/@-]{7,24}", 3..12)
    ) {
        let conteudo = format!("v\n{}\n", valores.iter().map(|v| format!("\"{v}\"")).collect::<Vec<_>>().join("\n"));
        // Garante que a coluna não seja bloqueada: valores longos o bastante.
        prop_assume!(valores.iter().filter(|v| v.chars().filter(|c| c.is_alphanumeric()).count() >= 5).count() * 2 > valores.len());
        let t = tratar(&conteudo, &coluna("v", "cifra_reversivel", "tipo = \"texto\"\n"), Segredo::GerarChave);
        let tratado = fs::read_to_string(t.saida()).unwrap();
        for (o, n) in conteudo.lines().zip(tratado.lines()).skip(1) {
            prop_assert_eq!(o.chars().count(), n.chars().count());
            for (a, b) in o.chars().zip(n.chars()) {
                prop_assert_eq!(a.is_ascii_digit(), b.is_ascii_digit());
                prop_assert_eq!(a.is_uppercase(), b.is_uppercase());
                prop_assert_eq!(a.is_ascii(), b.is_ascii());
                if !a.is_alphanumeric() { prop_assert_eq!(a, b); }
            }
        }
        let texto = t.rel.chave_gerada.as_ref().unwrap().texto().to_string();
        prop_assert_eq!(reverter_em(&t, chave(&texto)).unwrap(), conteudo);
    }
}
