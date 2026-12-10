//! Testes pela costura pública do núcleo: `executar` com arquivos reais (fictícios).

use std::fs;
use std::path::{Path, PathBuf};

use pii_veil_nucleo::{ArquivoEntrada, Erro, Opcoes, Receita, Tipo, executar};
use tempfile::TempDir;

fn receita(toml: &str) -> Receita {
    Receita::de_toml(&format!("versao = 1\n{toml}")).expect("receita válida")
}

fn escrever(dir: &Path, nome: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.join(nome);
    fs::write(&p, bytes).unwrap();
    p
}

/// Executa sobre um único arquivo e devolve os bytes da saída padrão.
fn tratar(entrada: &[u8], toml: &str) -> Vec<u8> {
    let dir = TempDir::new().unwrap();
    let p = escrever(dir.path(), "dados.csv", entrada);
    executar(
        &receita(toml),
        &[ArquivoEntrada::new(&p)],
        &Opcoes::default(),
    )
    .unwrap();
    fs::read(dir.path().join("dados_tratado.csv")).unwrap()
}

fn redigir(colunas: &[&str]) -> String {
    colunas
        .iter()
        .map(|c| format!("[[colunas]]\nnome = \"{c}\"\ntecnica = \"redacao\"\n"))
        .collect()
}

// ---------------------------------------------------------------- ida e volta

#[test]
fn receita_vazia_devolve_o_arquivo_identico() {
    let casos: &[&[u8]] = &[
        b"a,b\n1,2\n",
        b"a,b\r\n1,2\r\n",
        b"a,b\n1,2",
        b"\xEF\xBB\xBFnome;cidade\r\nAna;Santos\r\n",
        b"a,b\n\"linha 1\nlinha 2\",\"diz \"\"oi\"\"\"\n",
        b"a,b,c\n1\n1,2,3,4\n\n,,\n",
        b"nome;cidade\r\nJos\xe9;S\xe3o Paulo\r\n",
        b"a,b\r1,2\r",
        b"a,b\n\"ab\"c,d\n",
        b"a,b\n\"nunca fecha,1\n2,3\n",
        b"",
        b"so,cabecalho\n",
        b"a\tb\n1\t2\n",
        b"a|b\n 1 | 2 \n",
    ];
    for (i, entrada) in casos.iter().enumerate() {
        assert_eq!(tratar(entrada, ""), *entrada, "caso {i}");
    }
}

// ---------------------------------------------------------------- redação

#[test]
fn redacao_de_texto_preserva_pontuacao_aspas_e_colunas_nao_tratadas() {
    let entrada = "id;nome;cpf;obs\r\n\
                   1;\"Maria da Silva\";123.456.789-09;\"x;y\"\r\n\
                   2;;98765432100;ok\r\n\
                   3;JOÃO  PÉ;111.222.333-4\r\n";
    let esperado = "id;nome;cpf;obs\r\n\
                    1;\"***** ** *****\";***.***.***-**;\"x;y\"\r\n\
                    2;;***********;ok\r\n\
                    3;****  **;***.***.***-*\r\n";
    let saida = tratar(entrada.as_bytes(), &redigir(&["nome", "cpf"]));
    assert_eq!(String::from_utf8(saida).unwrap(), esperado);
}

#[test]
fn simbolo_customizado() {
    let saida = tratar(
        b"nome\nAna Lu\n",
        "[[colunas]]\nnome = \"nome\"\ntecnica = \"redacao\"\nsimbolo = \"#\"\n",
    );
    assert_eq!(saida, b"nome\n### ##\n");
}

#[test]
fn redacao_de_numeros_e_datas_usa_valor_fixo_ou_nulo() {
    let entrada = "id,salario,nasc,data_iso\n\
                   10,4520.50,14/03/1985,1985-03-14\n\
                   11,,02/11/1972,\n\
                   12,7810,21/07/1999,1999-07-21\n";
    let toml = "\
[[colunas]]
nome = \"id\"
tecnica = \"redacao\"

[[colunas]]
nome = \"salario\"
tecnica = \"redacao\"
substituir_por = \"nulo\"

[[colunas]]
nome = \"nasc\"
tecnica = \"redacao\"

[[colunas]]
nome = \"data_iso\"
tecnica = \"redacao\"
valor_fixo = \"2000-01-01\"
";
    let esperado = "id,salario,nasc,data_iso\n\
                    0,,01/01/1900,2000-01-01\n\
                    0,,01/01/1900,\n\
                    0,,01/01/1900,2000-01-01\n";
    assert_eq!(
        String::from_utf8(tratar(entrada.as_bytes(), toml)).unwrap(),
        esperado
    );
}

#[test]
fn tipo_inferido_e_tipo_forcado() {
    let entrada = b"doc\n98765432100\n12345678901\n";
    // Só dígitos, sem zero à esquerda: inferido como inteiro -> valor fixo.
    assert_eq!(tratar(entrada, &redigir(&["doc"])), b"doc\n0\n0\n");
    // Forçado como texto -> cada dígito vira símbolo.
    let forcado = "[[colunas]]\nnome = \"doc\"\ntecnica = \"redacao\"\ntipo = \"texto\"\n";
    assert_eq!(tratar(entrada, forcado), b"doc\n***********\n***********\n");
    // Zero à esquerda é identificador, não número: inferido como texto.
    assert_eq!(tratar(b"doc\n0123\n", &redigir(&["doc"])), b"doc\n****\n");
}

#[test]
fn arquivo_windows_1252_continua_windows_1252() {
    let saida = tratar(
        b"nome;cidade\r\nJos\xe9;S\xe3o Paulo\r\n",
        &redigir(&["nome"]),
    );
    assert_eq!(saida, b"nome;cidade\r\n****;S\xe3o Paulo\r\n");
}

// ---------------------------------------------------------------- saídas

#[test]
fn saida_padrao_nome_customizado_e_pasta_de_destino() {
    let dir = TempDir::new().unwrap();
    let destino = dir.path().join("tratados");
    fs::create_dir(&destino).unwrap();
    let a = escrever(dir.path(), "pacientes.csv", b"nome\nAna\n");
    let b = escrever(dir.path(), "exames.csv", b"nome\nBia\n");

    let rel = executar(
        &receita(&redigir(&["nome"])),
        &[
            ArquivoEntrada::new(&a).com_saida("anonimo.csv"),
            ArquivoEntrada::new(&b),
        ],
        &Opcoes {
            pasta_saida: Some(destino.clone()),
            ..Opcoes::default()
        },
    )
    .unwrap();

    assert_eq!(
        fs::read(destino.join("anonimo.csv")).unwrap(),
        b"nome\n***\n"
    );
    assert_eq!(
        fs::read(destino.join("exames_tratado.csv")).unwrap(),
        b"nome\n***\n"
    );
    assert_eq!(rel.caminho, destino.join("anonimo.relatorio.md"));
    assert!(rel.caminho.exists());
    // Originais intactos.
    assert_eq!(fs::read(&a).unwrap(), b"nome\nAna\n");
}

#[test]
fn o_original_nunca_e_sobrescrito_e_nada_e_gravado_em_caso_de_erro() {
    let dir = TempDir::new().unwrap();
    let a = escrever(dir.path(), "dados.csv", b"nome\nAna\n");
    let r = receita(&redigir(&["nome"]));

    let erro = executar(
        &r,
        &[ArquivoEntrada::new(&a).com_saida("dados.csv")],
        &Opcoes::default(),
    )
    .unwrap_err();
    assert!(matches!(erro, Erro::SaidaIgualEntrada(_)), "{erro}");
    assert_eq!(fs::read(&a).unwrap(), b"nome\nAna\n");
    assert!(!dir.path().join("dados.relatorio.md").exists());

    // Saída existente: recusada sem a opção de sobrescrever.
    escrever(dir.path(), "dados_tratado.csv", b"antigo");
    let erro = executar(&r, &[ArquivoEntrada::new(&a)], &Opcoes::default()).unwrap_err();
    assert!(matches!(erro, Erro::SaidaExiste(_)), "{erro}");
    assert_eq!(
        fs::read(dir.path().join("dados_tratado.csv")).unwrap(),
        b"antigo"
    );

    let opcoes = Opcoes {
        sobrescrever: true,
        ..Opcoes::default()
    };
    executar(&r, &[ArquivoEntrada::new(&a)], &opcoes).unwrap();
    assert_eq!(
        fs::read(dir.path().join("dados_tratado.csv")).unwrap(),
        b"nome\n***\n"
    );
}

#[test]
fn duas_entradas_com_a_mesma_saida_sao_recusadas() {
    let dir = TempDir::new().unwrap();
    let a = escrever(dir.path(), "a.csv", b"x\n1\n");
    let b = escrever(dir.path(), "b.csv", b"x\n1\n");
    let erro = executar(
        &Receita::vazia(),
        &[
            ArquivoEntrada::new(&a).com_saida("s.csv"),
            ArquivoEntrada::new(&b).com_saida("s.csv"),
        ],
        &Opcoes::default(),
    )
    .unwrap_err();
    assert!(matches!(erro, Erro::SaidaRepetida(_)), "{erro}");
}

// ---------------------------------------------------------------- relatório

#[test]
fn relatorio_conta_por_coluna_e_lista_colunas_ausentes() {
    let dir = TempDir::new().unwrap();
    let a = escrever(dir.path(), "a.csv", b"nome,idade\nAna,30\n,41\nBia,\n");
    let b = escrever(dir.path(), "b.csv", b"idade\n50\n");
    let rel = executar(
        &receita(&redigir(&["nome", "idade"])),
        &[ArquivoEntrada::new(&a), ArquivoEntrada::new(&b)],
        &Opcoes::default(),
    )
    .unwrap();

    let ra = &rel.arquivos[0];
    assert_eq!(ra.registros, 3);
    assert_eq!(
        (
            ra.colunas[0].nome.as_str(),
            ra.colunas[0].tratados,
            ra.colunas[0].nulos
        ),
        ("nome", 2, 1)
    );
    assert_eq!(
        (
            ra.colunas[1].tipo,
            ra.colunas[1].tratados,
            ra.colunas[1].nulos
        ),
        (Tipo::Inteiro, 2, 1)
    );
    assert_eq!(rel.arquivos[1].ausentes, vec!["nome".to_string()]);

    let md = fs::read_to_string(&rel.caminho).unwrap();
    assert!(
        md.contains("| nome | texto | redação | 2 | 1 | 0 |"),
        "{md}"
    );
    assert!(md.contains("ausentes neste arquivo: `nome`"), "{md}");
}

// ---------------------------------------------------------------- sem vazamento (D32)

const SEGREDOS: [&str; 4] = [
    "Zuleica",
    "Ximenes",
    "123.456.789-09",
    "segredo@exemplo.com",
];

fn arquivo_com_segredos(dir: &Path) -> PathBuf {
    escrever(
        dir,
        "segredos.csv",
        "nome,sobrenome,cpf,email,idade,nasc\n\
         Zuleica,Ximenes,123.456.789-09,segredo@exemplo.com,30,1985-03-14\n"
            .as_bytes(),
    )
}

fn sem_segredos(texto: &str) {
    for s in SEGREDOS {
        assert!(!texto.contains(s), "vazou \"{s}\" em: {texto}");
    }
}

#[test]
fn relatorio_e_mensagens_de_erro_nao_contem_valores_dos_dados() {
    let dir = TempDir::new().unwrap();
    let p = arquivo_com_segredos(dir.path());

    let rel = executar(
        &receita(&redigir(&[
            "nome",
            "sobrenome",
            "cpf",
            "email",
            "idade",
            "nasc",
        ])),
        &[ArquivoEntrada::new(&p)],
        &Opcoes::default(),
    )
    .unwrap();
    sem_segredos(&fs::read_to_string(&rel.caminho).unwrap());
    sem_segredos(&format!("{rel:?}"));
    sem_segredos(
        &String::from_utf8(fs::read(dir.path().join("segredos_tratado.csv")).unwrap()).unwrap(),
    );

    let receitas_ruins = [
        "[[colunas]]\nnome = \"inexistente\"\ntecnica = \"redacao\"\n",
        "[[colunas]]\nnome = \"idade\"\ntecnica = \"redacao\"\nvalor_fixo = \"abc\"\n",
        "[[colunas]]\nnome = \"idade\"\ntecnica = \"redacao\"\nsimbolo = \"#\"\n",
        "[[colunas]]\nnome = \"nome\"\ntecnica = \"redacao\"\nsimbolo = \",\"\n",
        "[[colunas]]\nnome = \"nome\"\ntecnica = \"redacao\"\nvalor_fixo = \"0\"\n",
        "[[colunas]]\nnome = \"nasc\"\ntecnica = \"redacao\"\nsubstituir_por = \"nulo\"\nvalor_fixo = \"2000-01-01\"\n",
    ];
    for r in receitas_ruins {
        let erro = executar(
            &receita(r),
            &[ArquivoEntrada::new(&p)],
            &Opcoes {
                sobrescrever: true,
                ..Opcoes::default()
            },
        )
        .unwrap_err();
        sem_segredos(&erro.to_string());
        sem_segredos(&format!("{erro:?}"));
    }

    // Símbolo não representável em Windows-1252.
    let p1252 = escrever(dir.path(), "latin.csv", b"nome\nZuleica Jos\xe9\n");
    let erro = executar(
        &receita("[[colunas]]\nnome = \"nome\"\ntecnica = \"redacao\"\nsimbolo = \"\u{2605}\"\n"),
        &[ArquivoEntrada::new(&p1252)],
        &Opcoes::default(),
    )
    .unwrap_err();
    assert!(matches!(erro, Erro::NaoRepresentavel { .. }), "{erro}");
    sem_segredos(&format!("{erro} {erro:?}"));
    assert!(!dir.path().join("latin_tratado.csv").exists());
}

// ---------------------------------------------------------------- receita

#[test]
fn receita_rejeita_erros_de_configuracao() {
    assert!(matches!(
        Receita::de_toml("versao = 2"),
        Err(Erro::VersaoReceita(2))
    ));
    assert!(matches!(
        Receita::de_toml("versao = 1\nchave = \"x\""),
        Err(Erro::Receita { .. })
    ));
    assert!(matches!(
        Receita::de_toml("versao = 1\n[[colunas]]\nnome = \"a\"\ntecnica = \"magia\""),
        Err(Erro::Receita { .. })
    ));
    assert!(matches!(
        Receita::de_toml(&format!("versao = 1\n{}", redigir(&["a", "a"]))),
        Err(Erro::ColunaRepetidaNaReceita(_))
    ));
}

#[test]
fn erro_de_receita_nao_mostra_o_conteudo_do_arquivo() {
    use pii_veil_nucleo::ProblemaReceita;

    // Um arquivo de dados escolhido por engano como receita, ou uma receita com valores
    // estranhos: a mensagem diz onde e que tipo de problema há, nunca o texto (D32).
    let casos = [
        (
            "nome,cpf\nMaria Secreta,123.456.789-09\n",
            ProblemaReceita::Sintaxe,
            1,
        ),
        (
            "versao = 1\nMaria_Secreta = \"123.456.789-09\"\n",
            ProblemaReceita::CampoDesconhecido,
            2,
        ),
        (
            "versao = \"Maria Secreta 123.456.789-09\"\n",
            ProblemaReceita::ValorInvalido,
            1,
        ),
        (
            "versao = 1\n\n[[colunas]]\nnome = \"a\"\ntecnica = \"Maria Secreta 123.456.789-09\"\n",
            ProblemaReceita::ValorInvalido,
            5,
        ),
        (
            "versao = 1\n[[colunas]]\nnome = \"Maria Secreta 123.456.789-09\"\n",
            ProblemaReceita::CampoAusente,
            2,
        ),
    ];
    for (texto, esperado, linha_esperada) in casos {
        let erro = Receita::de_toml(texto).unwrap_err();
        let mensagem = format!("{erro} {erro:?}");
        for vazado in ["Maria", "Secreta", "123.456", "789-09", "nome,cpf"] {
            assert!(!mensagem.contains(vazado), "vazou {vazado:?}: {mensagem}");
        }
        match erro {
            Erro::Receita {
                problema, linha, ..
            } => {
                assert_eq!(problema, esperado, "{texto}");
                assert_eq!(linha, Some(linha_esperada), "{texto}");
            }
            outro => panic!("erro inesperado: {outro:?}"),
        }
    }
}

#[test]
fn receita_ida_e_volta_em_toml() {
    let r = receita(
        "[[colunas]]\nnome = \"salario\"\ntecnica = \"redacao\"\nsubstituir_por = \"nulo\"\ntipo = \"decimal\"\n",
    );
    assert_eq!(Receita::de_toml(&r.para_toml()).unwrap(), r);
}

#[test]
fn identificadores_de_tecnica_e_tipo_sao_os_da_receita() {
    use pii_veil_nucleo::NomeTecnica;

    // A interface monta as chaves dos seus textos com estes identificadores: são os
    // mesmos valores fixos que a receita usa.
    for tecnica in NomeTecnica::TODAS {
        for tipo in [Tipo::Texto, Tipo::Inteiro, Tipo::Decimal, Tipo::Data] {
            let r = receita(&format!(
                "[[colunas]]\nnome = \"c\"\ntecnica = \"{}\"\ntipo = \"{}\"\n",
                tecnica.identificador(),
                tipo.identificador()
            ));
            assert_eq!(r.colunas[0].tecnica, tecnica);
            assert_eq!(r.colunas[0].tipo, Some(tipo));
        }
    }
}

// ---------------------------------------------------------------- uma coluna só (#21)

#[test]
fn arquivo_de_uma_coluna_nao_divide_valores_com_virgula() {
    let dir = TempDir::new().unwrap();
    let p = escrever(dir.path(), "v.csv", b"valor\n4520,50\n7810,00\n\n12,5\n");
    // Ida e volta idêntica.
    let rel = executar(
        &Receita::vazia(),
        &[ArquivoEntrada::new(&p)],
        &Opcoes::default(),
    )
    .unwrap();
    assert_eq!(
        fs::read(&rel.arquivos[0].saida).unwrap(),
        fs::read(&p).unwrap()
    );
    assert_eq!(rel.arquivos[0].delimitador, None);

    // Tratada inteira: o ruído mantém NNNN,NN.
    let rel = executar(
        &receita("[[colunas]]\nnome = \"valor\"\ntecnica = \"ruido\"\npercentual = 5\n"),
        &[ArquivoEntrada::new(&p)],
        &Opcoes {
            sobrescrever: true,
            ..Opcoes::default()
        },
    )
    .unwrap();
    assert_eq!(rel.arquivos[0].colunas[0].tipo, Tipo::Decimal);
    let saida = fs::read_to_string(&rel.arquivos[0].saida).unwrap();
    let linhas: Vec<&str> = saida.lines().collect();
    assert_eq!(linhas[0], "valor");
    for (l, casas) in [(linhas[1], 2), (linhas[2], 2), (linhas[4], 1)] {
        let (_, fracao) = l.split_once(',').unwrap_or_else(|| panic!("{l}"));
        assert_eq!(fracao.len(), casas, "{l}");
        assert!(!l.contains('"'), "sem aspas acrescentadas: {l}");
    }
    assert_eq!(linhas[3], "", "linha vazia continua vazia");
}

#[test]
fn delimitador_no_cabecalho_continua_detectado() {
    for (conteudo, esperado) in [
        (&b"a;b\n1,5;2\n"[..], Some(';')),
        (b"a,b\n1;5,2\n", Some(',')),
        (b"a\tb\n1\t2\n", Some('\t')),
        (b"a|b\n1|2\n", Some('|')),
        (b"\"a,b\"\n1\n", None),
    ] {
        let dir = TempDir::new().unwrap();
        let p = escrever(dir.path(), "d.csv", conteudo);
        let i = pii_veil_nucleo::inspecionar(&[p]).unwrap();
        assert_eq!(
            i.arquivos[0].delimitador,
            esperado,
            "{}",
            String::from_utf8_lossy(conteudo)
        );
    }
}

// ---------------------------------------------------------------- progresso

/// Executa registrando cada fração de progresso informada.
fn fracoes_de_progresso(receita: &Receita, arquivos: &[ArquivoEntrada]) -> Vec<f32> {
    use std::sync::{Arc, Mutex};

    let fracoes = Arc::new(Mutex::new(Vec::new()));
    let registro = fracoes.clone();
    let opcoes = Opcoes {
        progresso: Some(pii_veil_nucleo::Progresso::new(move |f| {
            registro.lock().unwrap().push(f)
        })),
        ..Opcoes::default()
    };
    executar(receita, arquivos, &opcoes).unwrap();
    fracoes.lock().unwrap().clone()
}

#[test]
fn progresso_anda_durante_o_tratamento_de_um_arquivo_grande() {
    let dir = TempDir::new().unwrap();
    let mut csv = String::from("a,b,c,d,e,f\n");
    for i in 0..2000 {
        csv.push_str(&format!("x{i},y{i},z{i},w{i},v{i},{i}\n"));
    }
    let p = escrever(dir.path(), "grande.csv", csv.as_bytes());

    let fracoes = fracoes_de_progresso(
        &receita(&redigir(&["a", "b", "c", "d", "e"])),
        &[ArquivoEntrada::new(&p)],
    );

    assert_eq!(fracoes.first(), Some(&0.0));
    assert_eq!(fracoes.last(), Some(&1.0));
    assert!(
        fracoes.windows(2).all(|p| p[0] <= p[1]),
        "só avança: {fracoes:?}"
    );
    // Por etapa seriam 5 avisos (início, ler, transformar, gravar, fim): o tratamento
    // das colunas também precisa fazer a barra andar.
    let mut distintas = fracoes.clone();
    distintas.dedup();
    assert!(
        distintas.len() > 5,
        "anda durante o tratamento das colunas: {fracoes:?}"
    );
}

#[test]
fn executar_informa_o_progresso_do_inicio_ao_fim() {
    let dir = TempDir::new().unwrap();
    let a = escrever(dir.path(), "a.csv", b"nome,x\nAna,1\nBia,2\n");
    let b = escrever(dir.path(), "b.csv", b"nome\nCaio\n");
    let fracoes = fracoes_de_progresso(
        &receita(&redigir(&["nome"])),
        &[ArquivoEntrada::new(&a), ArquivoEntrada::new(&b)],
    );
    assert!(
        fracoes.len() >= 4,
        "uma etapa por arquivo, ao menos: {fracoes:?}"
    );
    assert_eq!(fracoes.first(), Some(&0.0));
    assert_eq!(fracoes.last(), Some(&1.0));
    assert!(
        fracoes.windows(2).all(|p| p[0] <= p[1]),
        "só avança: {fracoes:?}"
    );
}

// ---------------------------------------------------------------- idioma (D30)

#[test]
fn relatorio_e_receita_saem_no_idioma_escolhido() {
    use pii_veil_nucleo::Idioma;

    let dir = TempDir::new().unwrap();
    let p = escrever(dir.path(), "d.csv", b"nome,idade\nAna,30\n,41\n");
    let opcoes = Opcoes {
        idioma: Idioma::En,
        ..Opcoes::default()
    };
    let rel = executar(
        &receita(&format!(
            "{}[[colunas]]\nnome = \"idade\"\ntecnica = \"redacao\"\nsubstituir_por = \"nulo\"\n",
            redigir(&["nome"])
        )),
        &[ArquivoEntrada::new(&p)],
        &opcoes,
    )
    .unwrap();

    let md = fs::read_to_string(&rel.caminho).unwrap();
    assert_eq!(md, rel.markdown());
    for esperado in [
        "# pii-veil report",
        "| Column | Type | Technique | Values treated | Nulls kept | Skipped |",
        "| nome | text | redaction | 1 | 1 | 0 |",
        "| idade | integer | redaction | 2 | 0 | 0 |",
        "Encoding: UTF-8",
        "comma",
    ] {
        assert!(md.contains(esperado), "falta {esperado:?}:\n{md}");
    }
    for portugues in ["Relatório", "Coluna", "redação", "texto", "vírgula"] {
        assert!(!md.contains(portugues), "sobrou {portugues:?}:\n{md}");
    }

    let caminho_receita = rel.receita.as_ref().unwrap();
    let texto = fs::read_to_string(caminho_receita).unwrap();
    assert!(texto.starts_with("# pii-veil recipe"), "{texto}");
    assert!(texto.contains("idioma = \"en\""), "{texto}");
    let lida = Receita::carregar(caminho_receita).unwrap();
    assert_eq!(lida.idioma, Some(Idioma::En));
    assert_eq!(lida.colunas.len(), 2);

    // O padrão continua português.
    let p2 = escrever(dir.path(), "e.csv", b"nome\nAna\n");
    let rel = executar(
        &receita(&redigir(&["nome"])),
        &[ArquivoEntrada::new(&p2)],
        &Opcoes::default(),
    )
    .unwrap();
    assert!(rel.markdown().starts_with("# Relatório do pii-veil"));
    let texto = fs::read_to_string(rel.receita.unwrap()).unwrap();
    assert!(texto.starts_with("# Receita do pii-veil"), "{texto}");
    assert!(texto.contains("idioma = \"pt\""), "{texto}");
}
