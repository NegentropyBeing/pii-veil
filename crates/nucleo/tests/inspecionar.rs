//! Testes pela costura pública: `inspecionar` com arquivos reais (fictícios).

use std::fs;
use std::path::{Path, PathBuf};

use pii_veil_nucleo::{Categoria, Inspecao, InspecaoColuna, Tipo, Valores, inspecionar};
use tempfile::TempDir;

fn inspecionar_bytes(bytes: &[u8]) -> Inspecao {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("t.csv");
    fs::write(&p, bytes).unwrap();
    inspecionar(&[p]).unwrap()
}

fn coluna<'a>(i: &'a Inspecao, nome: &str) -> &'a InspecaoColuna {
    i.arquivos[0]
        .colunas
        .iter()
        .find(|c| c.nome == nome)
        .unwrap_or_else(|| panic!("coluna {nome} não encontrada"))
}

fn categoria(i: &Inspecao, nome: &str) -> Option<Categoria> {
    coluna(i, nome).suspeita.map(|s| s.categoria)
}

fn exemplo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../exemplos/pacientes.csv")
}

#[test]
fn arquivo_de_exemplo_tem_tipos_e_suspeitas_esperados() {
    let i = inspecionar(&[exemplo()]).unwrap();
    let a = &i.arquivos[0];
    assert_eq!(
        (a.codificacao, a.delimitador, a.registros),
        ("UTF-8", Some(';'), 6)
    );

    let esperado: [(&str, Tipo, Option<Categoria>); 9] = [
        ("id_paciente", Tipo::Inteiro, None),
        ("nome", Tipo::Texto, Some(Categoria::NomePessoa)),
        ("cpf", Tipo::Texto, Some(Categoria::Cpf)),
        ("nascimento", Tipo::Data, Some(Categoria::DataNascimento)),
        ("sexo", Tipo::Texto, None),
        ("cidade", Tipo::Texto, None),
        ("email", Tipo::Texto, Some(Categoria::Email)),
        ("salario", Tipo::Decimal, None),
        ("matricula", Tipo::Texto, Some(Categoria::Identificador)),
    ];
    for (nome, tipo, cat) in esperado {
        let c = coluna(&i, nome);
        assert_eq!(
            (c.tipo, c.suspeita.map(|s| s.categoria)),
            (tipo, cat),
            "{nome}"
        );
    }
    let nome = coluna(&i, "nome").suspeita.unwrap();
    assert!(nome.pelo_nome && nome.pelo_conteudo);
    let nasc = coluna(&i, "nascimento").suspeita.unwrap();
    assert!(nasc.pelo_nome && !nasc.pelo_conteudo);
    assert_eq!(coluna(&i, "email").nulos, 1);
}

#[test]
fn detecta_pelo_conteudo_com_nomes_de_coluna_neutros() {
    let i = inspecionar_bytes(
        "a;b;c;d;e;f;g\n\
         Maria Souza;123.456.789-09;x@y.com;(11) 98765-4321;01310-100;12.345.678/0001-95;AB12345X\n\
         JOÃO PEREIRA;98765432100;z@w.org;+55 21 2345-6789;20040-002;11.222.333/0001-81;CD67890Y\n\
         dra. helena lima;111.222.333-4;q@r;(21)99999-0000;30130-010;11222333000181;EF13579Z\n"
            .as_bytes(),
    );
    let esperado = [
        ("a", Categoria::NomePessoa),
        ("b", Categoria::Cpf),
        ("c", Categoria::Email),
        ("d", Categoria::Telefone),
        ("e", Categoria::Cep),
        ("f", Categoria::Cnpj),
        ("g", Categoria::Identificador),
    ];
    for (nome, cat) in esperado {
        let s = coluna(&i, nome)
            .suspeita
            .unwrap_or_else(|| panic!("{nome} sem suspeita"));
        assert_eq!(s.categoria, cat, "{nome}");
        assert!(s.pelo_conteudo && !s.pelo_nome, "{nome}");
    }
}

#[test]
fn detecta_pelo_nome_da_coluna_mesmo_vazia() {
    let i = inspecionar_bytes(
        b"Telefone_Celular,dtNascimento,nome_mae,RG,cep,endereco,cartao_sus,e-mail\n,,,,,,,\n",
    );
    let esperado = [
        ("Telefone_Celular", Categoria::Telefone),
        ("dtNascimento", Categoria::DataNascimento),
        ("nome_mae", Categoria::NomePessoa),
        ("RG", Categoria::Rg),
        ("cep", Categoria::Cep),
        ("endereco", Categoria::Endereco),
        ("cartao_sus", Categoria::Identificador),
        ("e-mail", Categoria::Email),
    ];
    for (nome, cat) in esperado {
        assert_eq!(categoria(&i, nome), Some(cat), "{nome}");
        assert_eq!(coluna(&i, nome).nulos, 1, "{nome}");
    }
}

#[test]
fn nao_marca_colunas_comuns_que_nao_sao_pii() {
    let i = inspecionar_bytes(
        "id,id_paciente,municipio,nome_cidade,cod_produto,valor,status,data_exame\n\
         1,1001,São Paulo,Campinas,P-001,10.5,ativo,2024-01-02\n\
         2,1002,Ribeirão Preto,Santos,P-002,7,inativo,2024-01-03\n\
         3,1003,Vitória,São José dos Campos,P-003,3.25,ativo,2024-01-04\n"
            .as_bytes(),
    );
    for c in &i.arquivos[0].colunas {
        assert_eq!(c.suspeita, None, "{} marcada indevidamente", c.nome);
    }
}

#[test]
fn nada_e_alterado_e_nada_vaza() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("segredos.csv");
    let conteudo = "nome,cpf\nZuleica Ximenes,123.456.789-09\n";
    fs::write(&p, conteudo).unwrap();
    let i = inspecionar(std::slice::from_ref(&p)).unwrap();

    assert_eq!(fs::read_to_string(&p).unwrap(), conteudo);
    assert_eq!(
        fs::read_dir(dir.path()).unwrap().count(),
        1,
        "nenhum arquivo criado"
    );
    let depurado = format!("{i:?}");
    for segredo in ["Zuleica", "Ximenes", "123.456.789-09"] {
        assert!(!depurado.contains(segredo), "vazou {segredo}");
    }
}

#[test]
fn varios_arquivos_e_windows_1252() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.csv");
    let b = dir.path().join("b.tsv");
    fs::write(&a, b"nome;cidade\r\nJos\xe9 Silva;S\xe3o Paulo\r\n").unwrap();
    fs::write(&b, b"cpf\tx\n123.456.789-09\t1\n").unwrap();
    let i = inspecionar(&[a, b]).unwrap();
    assert_eq!(i.arquivos.len(), 2);
    assert_eq!(
        (i.arquivos[0].codificacao, i.arquivos[0].delimitador),
        ("Windows-1252", Some(';'))
    );
    assert_eq!(
        i.arquivos[0].colunas[0].suspeita.map(|s| s.categoria),
        Some(Categoria::NomePessoa)
    );
    assert_eq!(i.arquivos[1].delimitador, Some('\t'));
    assert_eq!(
        i.arquivos[1].colunas[0].suspeita.map(|s| s.categoria),
        Some(Categoria::Cpf)
    );
}

#[test]
fn erros_de_entrada() {
    assert!(inspecionar(&[]).is_err());
    assert!(inspecionar(&[PathBuf::from("nao-existe.csv")]).is_err());
}

#[test]
fn cpf_so_com_digitos_e_detectado_mesmo_inferido_como_inteiro() {
    let i = inspecionar_bytes(b"x\n98765432100\n12345678909\n52998224725\n");
    let c = coluna(&i, "x");
    assert_eq!(c.tipo, Tipo::Inteiro);
    assert_eq!(c.suspeita.map(|s| s.categoria), Some(Categoria::Cpf));
}

// ---------------------------------------------------------------- valores (Prévia)

#[test]
fn valores_das_colunas_seguem_as_linhas_do_arquivo() {
    // A 3ª linha é irregular (sem a coluna `cpf`): os valores continuam alinhados.
    let i = inspecionar_bytes(b"nome,cpf\nAna,111.222.333-44\n,555\nBia\nCaio,999\n");
    let nome = &coluna(&i, "nome").valores;
    let cpf = &coluna(&i, "cpf").valores;
    assert_eq!((nome.len(), cpf.len()), (4, 4));
    fn ler(v: &Valores) -> Vec<Option<&str>> {
        (0..v.len()).map(|l| v.get(l)).collect()
    }
    assert_eq!(ler(nome), [Some("Ana"), None, Some("Bia"), Some("Caio")]);
    assert_eq!(
        ler(cpf),
        [Some("111.222.333-44"), Some("555"), None, Some("999")]
    );
    assert_eq!(nome.get(99), None, "fora do arquivo");
    assert_eq!(
        nome.primeiros(2),
        vec![Some("Ana".to_string()), None],
        "amostra para o antes → depois"
    );
}
