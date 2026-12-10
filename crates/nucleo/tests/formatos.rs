//! TSV, Parquet e XLSX (D12, D38, D40), pela costura pública: `inspecionar`, `executar` e
//! `reverter`. Os arquivos de entrada são gerados aqui.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow_array::{
    Array, ArrayRef, BooleanArray, Date32Array, Float64Array, Int64Array, ListArray, RecordBatch,
    StringArray, types::Int32Type,
};
use arrow_schema::{DataType, Field, Schema};
use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
use parquet::arrow::ArrowWriter;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use pii_veil_nucleo::{
    ArquivoEntrada, Erro, Idioma, Opcoes, Perda, Receita, Segredo, executar, inspecionar, reverter,
};
use rust_xlsxwriter::{Chart, ChartType, Color, ExcelDateTime, Format, Formula, Workbook};
use tempfile::TempDir;
use zeroize::Zeroizing;

fn receita(colunas: &str) -> Receita {
    Receita::de_toml(&format!("versao = 1\n{colunas}")).unwrap()
}

fn juntar(perdas: &[Perda], idioma: Idioma) -> String {
    perdas
        .iter()
        .map(|p| p.texto(idioma))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn coluna(nome: &str, extra: &str) -> String {
    format!("[[colunas]]\nnome = \"{nome}\"\n{extra}")
}

fn tratar(entrada: &Path, colunas: &str) -> Result<pii_veil_nucleo::Relatorio, Erro> {
    executar(
        &receita(colunas),
        &[ArquivoEntrada::new(entrada)],
        &Opcoes::default(),
    )
}

// ------------------------------------------------------------------ TSV

#[test]
fn tsv_com_zeros_a_esquerda() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.tsv");
    let original = "cpf\tnome\r\n01234567890\tAna Lu\r\n\t\"Bia, Silva\"\r\n";
    fs::write(&p, original).unwrap();
    let rel = tratar(&p, &coluna("cpf", "tecnica = \"redacao\"\n")).unwrap();
    assert_eq!(
        fs::read_to_string(&rel.arquivos[0].saida).unwrap(),
        "cpf\tnome\r\n***********\tAna Lu\r\n\t\"Bia, Silva\"\r\n"
    );
    assert_eq!(rel.arquivos[0].delimitador, Some('\t'));
}

// ------------------------------------------------------------------ Parquet

fn criar_parquet(caminho: &Path) {
    let esquema = Arc::new(Schema::new(vec![
        Field::new("id", DataType::Int64, false),
        Field::new("nome", DataType::Utf8, true),
        Field::new("cpf", DataType::Utf8, true),
        Field::new("nascimento", DataType::Date32, true),
        Field::new("salario", DataType::Float64, true),
        Field::new("ativo", DataType::Boolean, true),
        Field::new(
            "tags",
            DataType::List(Arc::new(Field::new_list_field(DataType::Int32, true))),
            true,
        ),
    ]));
    let colunas: Vec<ArrayRef> = vec![
        Arc::new(Int64Array::from(vec![1000001, 2000002, 3000003])),
        Arc::new(StringArray::from(vec![
            Some("Maria da Silva"),
            None,
            Some("JOÃO PEREIRA"),
        ])),
        Arc::new(StringArray::from(vec![
            Some("01234567890"),
            Some("123.456.789-09"),
            None,
        ])),
        Arc::new(Date32Array::from(vec![Some(5_551), None, Some(10_793)])),
        Arc::new(Float64Array::from(vec![Some(4520.5), Some(7810.0), None])),
        Arc::new(BooleanArray::from(vec![Some(true), Some(false), None])),
        Arc::new(ListArray::from_iter_primitive::<Int32Type, _, _>(vec![
            Some(vec![Some(1)]),
            None,
            Some(vec![]),
        ])),
    ];
    let lote = RecordBatch::try_new(esquema.clone(), colunas).unwrap();
    let mut saida = Vec::new();
    let mut w = ArrowWriter::try_new(&mut saida, esquema, None).unwrap();
    w.write(&lote).unwrap();
    w.close().unwrap();
    fs::write(caminho, saida).unwrap();
}

fn ler_parquet(caminho: &Path) -> RecordBatch {
    let bytes = bytes::Bytes::from(fs::read(caminho).unwrap());
    let lotes: Vec<RecordBatch> = ParquetRecordBatchReaderBuilder::try_new(bytes)
        .unwrap()
        .build()
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(lotes.len(), 1);
    lotes.into_iter().next().unwrap()
}

fn texto(lote: &RecordBatch, nome: &str) -> Vec<Option<String>> {
    let c = lote.column_by_name(nome).unwrap();
    let s = c.as_any().downcast_ref::<StringArray>().unwrap();
    (0..s.len())
        .map(|i| s.is_valid(i).then(|| s.value(i).to_string()))
        .collect()
}

#[test]
fn parquet_mantem_tipos_nativos_e_colunas_nao_tratadas() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.parquet");
    criar_parquet(&p);

    // Sem colunas tratadas: cópia byte a byte.
    let rel = tratar(&p, "").unwrap();
    assert_eq!(
        fs::read(&rel.arquivos[0].saida).unwrap(),
        fs::read(&p).unwrap()
    );
    fs::remove_file(&rel.arquivos[0].saida).unwrap();
    fs::remove_file(&rel.caminho).unwrap();
    fs::remove_file(rel.receita.unwrap()).unwrap();

    let colunas = coluna("nome", "tecnica = \"redacao\"\n")
        + &coluna("cpf", "tecnica = \"redacao\"\n")
        + &coluna("id", "tecnica = \"redacao\"\n")
        + &coluna(
            "nascimento",
            "tecnica = \"temperar\"\nforma = \"precisao\"\ntruncar = \"ano\"\n",
        )
        + &coluna("salario", "tecnica = \"ruido\"\npercentual = 10\n");
    let rel = tratar(&p, &colunas).unwrap();
    let antes = ler_parquet(&p);
    let depois = ler_parquet(&rel.arquivos[0].saida);

    assert_eq!(
        antes.schema(),
        depois.schema(),
        "esquema e tipos nativos iguais"
    );
    assert_eq!(depois.num_rows(), 3);
    for nome in ["ativo", "tags"] {
        assert_eq!(
            antes.column_by_name(nome),
            depois.column_by_name(nome),
            "{nome}"
        );
    }
    assert_eq!(
        texto(&depois, "nome"),
        [
            Some("***** ** *****".into()),
            None,
            Some("**** *******".into())
        ]
    );
    assert_eq!(
        texto(&depois, "cpf"),
        [
            Some("***********".into()),
            Some("***.***.***-**".into()),
            None
        ]
    );
    let ids = depois
        .column_by_name("id")
        .unwrap()
        .as_any()
        .downcast_ref::<Int64Array>()
        .unwrap();
    assert_eq!(ids.values().to_vec(), [0, 0, 0]);
    let datas = depois
        .column_by_name("nascimento")
        .unwrap()
        .as_any()
        .downcast_ref::<Date32Array>()
        .unwrap();
    assert_eq!(
        (datas.value(0), datas.is_null(1)),
        (5_479, true),
        "1985-03-14 → 1985-01-01"
    );
    let sal = depois
        .column_by_name("salario")
        .unwrap()
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap();
    assert!((sal.value(0) - 4520.5).abs() <= 452.06 && sal.is_null(2));
    assert_eq!(rel.arquivos[0].codificacao, "Parquet");
    assert!(rel.arquivos[0].perdas.is_empty());
}

#[test]
fn parquet_cifragem_reversivel_ida_e_volta() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.parquet");
    criar_parquet(&p);
    let colunas = coluna("nome", "tecnica = \"cifra_reversivel\"\n")
        + &coluna("cpf", "tecnica = \"cifra_reversivel\"\n")
        + &coluna("id", "tecnica = \"cifra_reversivel\"\n");
    let rel = tratar(&p, &colunas).unwrap();
    let tratado = ler_parquet(&rel.arquivos[0].saida);
    assert_ne!(texto(&tratado, "cpf"), texto(&ler_parquet(&p), "cpf"));

    let chave = rel.chave_gerada.unwrap().texto().to_string();
    let gravada = Receita::carregar(rel.receita.as_ref().unwrap()).unwrap();
    let r = reverter(
        &gravada,
        &[ArquivoEntrada::new(&rel.arquivos[0].saida)],
        &Opcoes {
            segredo: Segredo::Chave(Zeroizing::new(chave)),
            ..Opcoes::default()
        },
    )
    .unwrap();
    let restaurado = ler_parquet(&r.arquivos[0].saida);
    assert_eq!(restaurado, ler_parquet(&p));
}

#[test]
fn parquet_erros_de_tipo() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.parquet");
    criar_parquet(&p);
    let r = tratar(&p, &coluna("tags", "tecnica = \"redacao\"\n"));
    assert!(matches!(r, Err(Erro::ColunaNaoSuportada { .. })), "{r:?}");
    let r = tratar(
        &p,
        &coluna("id", "tecnica = \"redacao\"\ntipo = \"texto\"\n"),
    );
    assert!(matches!(r, Err(Erro::ValorForaDoTipo { .. })), "{r:?}");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "nada gravado");
}

// ------------------------------------------------------------------ XLSX

fn criar_xlsx(caminho: &Path) {
    let mut livro = Workbook::new();
    let data = Format::new().set_num_format("dd/mm/yyyy");
    let moeda = Format::new().set_num_format("#,##0.00");
    let destaque = Format::new().set_bold().set_background_color(Color::Yellow);

    let f = livro.add_worksheet();
    f.set_name("Pacientes").unwrap();
    for (c, t) in ["nome", "cpf", "nascimento", "salario", "dobro"]
        .iter()
        .enumerate()
    {
        f.write_string(0, c as u16, *t).unwrap();
    }
    f.write_string_with_format(1, 0, "Maria da Silva", &destaque)
        .unwrap();
    f.write_string(1, 1, "01234567890").unwrap();
    f.write_datetime_with_format(1, 2, ExcelDateTime::from_ymd(1985, 3, 14).unwrap(), &data)
        .unwrap();
    f.write_number_with_format(1, 3, 4520.5, &moeda).unwrap();
    f.write_formula(1, 4, Formula::new("=D2*2").set_result("9041"))
        .unwrap();
    f.write_string(2, 0, "JOÃO PEREIRA").unwrap();
    f.write_string(2, 1, "123.456.789-09").unwrap();
    f.write_datetime_with_format(2, 2, ExcelDateTime::from_ymd(1972, 11, 2).unwrap(), &data)
        .unwrap();
    f.write_number_with_format(2, 3, 7810.0, &moeda).unwrap();
    let mut grafico = Chart::new(ChartType::Column);
    grafico.add_series().set_values("Pacientes!$D$2:$D$3");
    f.insert_chart(5, 0, &grafico).unwrap();

    let e = livro.add_worksheet();
    e.set_name("Exames").unwrap();
    e.write_string(0, 0, "nome").unwrap();
    e.write_string(0, 1, "resultado").unwrap();
    e.write_string(1, 0, "Ana Lima").unwrap();
    e.write_number(1, 1, 13.2).unwrap();
    livro.save(caminho).unwrap();
}

fn abrir(caminho: &Path) -> Xlsx<Cursor<Vec<u8>>> {
    open_workbook_from_rs(Cursor::new(fs::read(caminho).unwrap())).unwrap()
}

fn celula(livro: &mut Xlsx<Cursor<Vec<u8>>>, aba: &str, pos: (u32, u32)) -> Data {
    livro
        .worksheet_range(aba)
        .unwrap()
        .get_value(pos)
        .cloned()
        .unwrap_or(Data::Empty)
}

fn formato(livro: &mut Xlsx<Cursor<Vec<u8>>>, aba: &str, pos: (u32, u32)) -> Option<String> {
    livro
        .worksheet_style(aba)
        .unwrap()
        .get(pos)
        .and_then(|s| s.number_format.as_ref())
        .map(|f| f.format_code.clone())
}

#[test]
fn inspecionar_xlsx_lista_abas_colunas_e_perdas() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.xlsx");
    criar_xlsx(&p);
    let i = inspecionar(&[p]).unwrap();
    let a = &i.arquivos[0];
    assert_eq!(
        (a.codificacao, a.delimitador, a.registros),
        ("XLSX", None, 3)
    );
    let rotulos: Vec<String> = a
        .colunas
        .iter()
        .map(|c| format!("{}/{}", c.aba.as_deref().unwrap(), c.nome))
        .collect();
    assert_eq!(
        rotulos,
        [
            "Pacientes/nome",
            "Pacientes/cpf",
            "Pacientes/nascimento",
            "Pacientes/salario",
            "Pacientes/dobro",
            "Exames/nome",
            "Exames/resultado"
        ]
    );
    let perdas = juntar(&a.perdas, Idioma::Pt);
    for esperado in [
        "fórmulas (1)",
        "cores, fontes e bordas",
        "gráficos",
        "larguras de coluna",
    ] {
        assert!(perdas.contains(esperado), "{perdas}");
    }
    let losses = juntar(&a.perdas, Idioma::En);
    for esperado in [
        "formulas (1)",
        "colours, fonts and borders",
        "charts",
        "column widths",
    ] {
        assert!(losses.contains(esperado), "{losses}");
    }
    assert!(
        a.colunas
            .iter()
            .any(|c| c.nome == "cpf" && c.suspeita.is_some())
    );
    // Valores para a Prévia, aba por aba, a partir da primeira linha de dados.
    let cpf = &a.colunas[1].valores;
    assert_eq!(
        (cpf.len(), cpf.get(0), cpf.get(1)),
        (2, Some("01234567890"), Some("123.456.789-09"))
    );
    assert_eq!(a.colunas[5].valores.primeiros(5), [Some("Ana Lima".into())]);
}

#[test]
fn inspecionar_parquet_devolve_os_valores_de_cada_registro() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.parquet");
    criar_parquet(&p);
    let i = inspecionar(&[p]).unwrap();
    let nome = &i.arquivos[0].colunas[1].valores;
    assert_eq!(
        nome.primeiros(3),
        [
            Some("Maria da Silva".into()),
            None,
            Some("JOÃO PEREIRA".into())
        ]
    );
}

#[test]
fn xlsx_mantem_abas_tipos_e_formatos() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.xlsx");
    criar_xlsx(&p);

    // Sem colunas tratadas: cópia exata (nada se perde).
    let rel = tratar(&p, "").unwrap();
    assert_eq!(
        fs::read(&rel.arquivos[0].saida).unwrap(),
        fs::read(&p).unwrap()
    );
    let receita_vazia = rel.receita.clone().unwrap();
    for f in [&rel.arquivos[0].saida, &rel.caminho, &receita_vazia] {
        fs::remove_file(f).unwrap();
    }

    let colunas =
        coluna("nome", "tecnica = \"redacao\"\n") + &coluna("cpf", "tecnica = \"redacao\"\n");
    let rel = tratar(&p, &colunas).unwrap();
    let saida = rel.arquivos[0].saida.clone();
    let mut l = abrir(&saida);
    assert_eq!(l.sheet_names(), ["Pacientes", "Exames"]);

    // Tratadas, nas duas abas.
    assert_eq!(
        celula(&mut l, "Pacientes", (1, 0)),
        Data::String("***** ** *****".into())
    );
    assert_eq!(
        celula(&mut l, "Pacientes", (1, 1)),
        Data::String("***********".into())
    );
    assert_eq!(
        celula(&mut l, "Exames", (1, 0)),
        Data::String("*** ****".into())
    );
    // Intactas: tipos, valores e formatos de número/data.
    assert_eq!(celula(&mut l, "Pacientes", (1, 3)), Data::Float(4520.5));
    assert_eq!(
        formato(&mut l, "Pacientes", (1, 3)).as_deref(),
        Some("#,##0.00")
    );
    assert!(matches!(
        celula(&mut l, "Pacientes", (1, 2)),
        Data::DateTime(_)
    ));
    assert_eq!(
        formato(&mut l, "Pacientes", (1, 2)).as_deref(),
        Some("dd/mm/yyyy")
    );
    assert_eq!(
        celula(&mut l, "Pacientes", (1, 4)),
        Data::Float(9041.0),
        "fórmula vira valor"
    );
    assert_eq!(celula(&mut l, "Exames", (1, 1)), Data::Float(13.2));

    let colunas_rel: Vec<String> = rel.arquivos[0]
        .colunas
        .iter()
        .map(|c| format!("{}/{}", c.aba.as_deref().unwrap(), c.nome))
        .collect();
    assert_eq!(
        colunas_rel,
        ["Pacientes/nome", "Pacientes/cpf", "Exames/nome"]
    );
    let md = fs::read_to_string(&rel.caminho).unwrap();
    assert!(
        md.contains("Perdas ao regravar o .xlsx") && md.contains("gráficos"),
        "{md}"
    );
    assert!(md.contains("| Pacientes › cpf |"), "{md}");
}

#[test]
fn xlsx_ruido_e_cifragem_reversivel() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.xlsx");
    criar_xlsx(&p);
    let colunas = coluna("salario", "tecnica = \"ruido\"\npercentual = 5\n")
        + &coluna(
            "nascimento",
            "tecnica = \"temperar\"\nforma = \"precisao\"\ntruncar = \"mes\"\n",
        )
        + &coluna("cpf", "tecnica = \"cifra_reversivel\"\n");
    let rel = tratar(&p, &colunas).unwrap();
    let saida = rel.arquivos[0].saida.clone();
    let mut l = abrir(&saida);
    match celula(&mut l, "Pacientes", (1, 3)) {
        Data::Float(v) => assert!((v - 4520.5).abs() <= 226.1, "{v}"),
        outro => panic!("salário deveria continuar número: {outro:?}"),
    }
    assert_eq!(
        formato(&mut l, "Pacientes", (1, 3)).as_deref(),
        Some("#,##0.00")
    );
    match celula(&mut l, "Pacientes", (1, 2)) {
        Data::DateTime(d) => assert_eq!(d.as_f64(), 31_107.0, "14/03/1985 → 01/03/1985"),
        outro => panic!("data deveria continuar data: {outro:?}"),
    }
    assert_eq!(
        formato(&mut l, "Pacientes", (1, 2)).as_deref(),
        Some("dd/mm/yyyy")
    );
    let cpf = celula(&mut l, "Pacientes", (1, 1));
    assert!(
        matches!(&cpf, Data::String(s) if s.len() == 11 && s != "01234567890"),
        "{cpf:?}"
    );

    let chave = rel.chave_gerada.unwrap().texto().to_string();
    let gravada = Receita::carregar(rel.receita.as_ref().unwrap()).unwrap();
    let r = reverter(
        &gravada,
        &[ArquivoEntrada::new(&saida)],
        &Opcoes {
            segredo: Segredo::Chave(Zeroizing::new(chave)),
            ..Opcoes::default()
        },
    )
    .unwrap();
    let mut l = abrir(&r.arquivos[0].saida);
    assert_eq!(
        celula(&mut l, "Pacientes", (1, 1)),
        Data::String("01234567890".into())
    );
    assert_eq!(
        celula(&mut l, "Pacientes", (2, 1)),
        Data::String("123.456.789-09".into())
    );
}

// ------------------------------------------------------------------ detecção e conversão (D49)

fn dados(nome: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/dados")
        .join(nome)
}

fn datas_da_coluna_a(livro: &mut calamine::Sheets<Cursor<Vec<u8>>>) -> Vec<(u16, u8, u8)> {
    let aba = livro.sheet_names()[0].clone();
    livro
        .worksheet_range(&aba)
        .unwrap()
        .rows()
        .filter_map(|l| match &l[0] {
            Data::DateTime(d) if d.is_datetime() => {
                let (a, m, d, ..) = d.to_ymd_hms_milli();
                Some((a, m, d))
            }
            Data::DateTimeIso(s) => Some((
                s[0..4].parse().unwrap(),
                s[5..7].parse().unwrap(),
                s[8..10].parse().unwrap(),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn xls_e_ods_sao_lidos_e_gravados_como_xlsx() {
    for nome in ["date.xls", "date_1904.xls", "date.ods"] {
        let dir = TempDir::new().unwrap();
        let p = dir.path().join(nome);
        fs::copy(dados(nome), &p).unwrap();
        let rel = tratar(&p, &coluna("15", "tecnica = \"redacao\"\n")).unwrap();
        let saida = &rel.arquivos[0].saida;
        assert_eq!(saida.extension().unwrap(), "xlsx", "{nome}");
        assert!(
            rel.arquivos[0].perdas[0].to_string().contains("para .xlsx"),
            "{nome}"
        );

        let mut antes =
            calamine::open_workbook_auto_from_rs(Cursor::new(fs::read(&p).unwrap())).unwrap();
        let mut depois =
            calamine::open_workbook_auto_from_rs(Cursor::new(fs::read(saida).unwrap())).unwrap();
        assert_eq!(antes.sheet_names(), depois.sheet_names(), "{nome}");
        // Datas iguais no calendário — inclusive vindas do sistema 1904.
        let datas = datas_da_coluna_a(&mut antes);
        assert!(!datas.is_empty(), "{nome}");
        assert_eq!(datas, datas_da_coluna_a(&mut depois), "{nome}");
        // Durações continuam durações, com o mesmo valor.
        let duracoes = |l: &mut calamine::Sheets<Cursor<Vec<u8>>>| -> Vec<f64> {
            let aba = l.sheet_names()[0].clone();
            l.worksheet_range(&aba)
                .unwrap()
                .rows()
                .filter_map(|r| match &r[0] {
                    Data::DateTime(d) if d.is_duration() => Some(d.as_f64()),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(duracoes(&mut antes), duracoes(&mut depois), "{nome}");
        // A coluna tratada virou 0 e continuou número.
        let aba = depois.sheet_names()[0].clone();
        let r = depois.worksheet_range(&aba).unwrap();
        assert!(
            r.rows()
                .skip(1)
                .all(|l| matches!(l[1], Data::Float(0.0) | Data::Int(0))),
            "{nome}"
        );
    }
}

#[test]
fn xls_que_na_verdade_e_texto_continua_texto() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("exportado.xls");
    fs::write(&p, "cpf\tnome\r\n01234567890\tAna\r\n").unwrap();
    let rel = tratar(&p, &coluna("cpf", "tecnica = \"redacao\"\n")).unwrap();
    assert_eq!(
        rel.arquivos[0].saida,
        dir.path().join("exportado_tratado.xls")
    );
    assert_eq!(
        fs::read_to_string(&rel.arquivos[0].saida).unwrap(),
        "cpf\tnome\r\n***********\tAna\r\n"
    );
    assert_eq!(rel.arquivos[0].delimitador, Some('\t'));
}

#[test]
fn xlsm_perde_macros_e_vira_xlsx() {
    use std::io::Write;
    let mut livro = Workbook::new();
    let f = livro.add_worksheet();
    f.write_string(0, 0, "nome").unwrap();
    f.write_string(1, 0, "Maria Souza").unwrap();
    let xlsx = livro.save_to_buffer().unwrap();
    let mut origem = zip::ZipArchive::new(Cursor::new(xlsx)).unwrap();
    let mut escritor = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..origem.len() {
        escritor.raw_copy_file(origem.by_index(i).unwrap()).unwrap();
    }
    escritor
        .start_file(
            "xl/vbaProject.bin",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    escritor.write_all(b"macro").unwrap();
    let xlsm = escritor.finish().unwrap().into_inner();

    let dir = TempDir::new().unwrap();
    let p = dir.path().join("macros.xlsm");
    fs::write(&p, xlsm).unwrap();
    let i = inspecionar(std::slice::from_ref(&p)).unwrap();
    let perdas = juntar(&i.arquivos[0].perdas, Idioma::Pt);
    assert!(
        perdas.contains("de .xlsm para .xlsx") && perdas.contains("macros (VBA)"),
        "{perdas}"
    );

    let rel = tratar(&p, &coluna("nome", "tecnica = \"redacao\"\n")).unwrap();
    assert_eq!(
        rel.arquivos[0].saida,
        dir.path().join("macros_tratado.xlsx")
    );
    let mut l = abrir(&rel.arquivos[0].saida);
    assert_eq!(
        celula(&mut l, "Sheet1", (1, 0)),
        Data::String("***** *****".into())
    );
}

#[test]
fn formatos_nao_suportados_e_arquivos_invalidos() {
    let dir = TempDir::new().unwrap();
    let casos: [(&str, &[u8]); 3] = [
        (
            "a.xls",
            b"<html><body><table><tr><td>x</td></tr></table></body></html>",
        ),
        ("b.xlsx", b"PK\x03\x04lixo"),
        ("c.zip", b"PAR1lixo"),
    ];
    for (nome, conteudo) in casos {
        let p: PathBuf = dir.path().join(nome);
        fs::write(&p, conteudo).unwrap();
        let r = inspecionar(std::slice::from_ref(&p));
        assert!(
            matches!(r, Err(Erro::FormatoHtml(_) | Erro::FormatoInvalido { .. })),
            "{nome}: {r:?}"
        );
    }
}
