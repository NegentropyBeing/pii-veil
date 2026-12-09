//! Operações Executar e Reverter (D28): aplicam uma receita a arquivos e gravam saídas,
//! relatório e — no Executar — a receita usada.
//!
//! Tudo é validado antes de gravar qualquer coisa: se algo falha (inclusive chave ou
//! senha errada), nenhum arquivo é escrito.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rand::SeedableRng;
use rand::rngs::StdRng;
use zeroize::Zeroizing;

use crate::cifra::{self, Mestra};
use crate::receita::{CifraReceita, ConfigColuna, ModoChave, NomeTecnica, Receita};
use crate::relatorio::{Relatorio, RelatorioArquivo, RelatorioColuna};
use crate::tabela::{Arquivo, Mudanca};
use crate::tecnicas::{self, Contexto, Resultado};
use crate::tipos::{self, Tipo};
use crate::{Erro, Idioma};

/// Sufixo do nome de saída do Executar quando nenhum nome é informado (D24).
pub const SUFIXO_PADRAO: &str = "_tratado";
/// Sufixo do nome de saída do Reverter (substitui `_tratado`, se houver).
pub const SUFIXO_RESTAURADO: &str = "_restaurado";

/// Um arquivo a tratar ou reverter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArquivoEntrada {
    pub caminho: PathBuf,
    /// Nome ou caminho da saída. Um nome simples vai para a pasta de saída (ou a pasta
    /// do original); sem nome, usa-se o sufixo padrão.
    pub saida: Option<PathBuf>,
}

impl ArquivoEntrada {
    pub fn new(caminho: impl Into<PathBuf>) -> Self {
        ArquivoEntrada {
            caminho: caminho.into(),
            saida: None,
        }
    }

    pub fn com_saida(mut self, saida: impl Into<PathBuf>) -> Self {
        self.saida = Some(saida.into());
        self
    }
}

/// O segredo da cifragem reversível (D17). Apagado da memória quando sai de escopo e
/// nunca exibido por `Debug`.
#[derive(Clone, Default, PartialEq, Eq)]
pub enum Segredo {
    /// Executar: gerar uma chave aleatória, devolvida uma única vez no relatório.
    #[default]
    GerarChave,
    /// Uma chave existente (64 dígitos hexadecimais), ex.: para reverter ou para manter a
    /// consistência com uma execução anterior.
    Chave(Zeroizing<String>),
    /// Uma senha, derivada com Argon2id.
    Senha(Zeroizing<String>),
}

impl fmt::Debug for Segredo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Segredo::GerarChave => "Segredo::GerarChave",
            Segredo::Chave(_) => "Segredo::Chave(***)",
            Segredo::Senha(_) => "Segredo::Senha(***)",
        })
    }
}

/// Chave gerada no Executar, para o usuário guardar. Só existe no relatório devolvido
/// ao chamador — nunca é gravada (D17).
#[derive(Clone, PartialEq, Eq)]
pub struct ChaveGerada(Zeroizing<String>);

impl ChaveGerada {
    pub fn texto(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ChaveGerada {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ChaveGerada(***)")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Opcoes {
    /// Pasta de destino. Sem ela, cada saída vai para a pasta do seu original.
    pub pasta_saida: Option<PathBuf>,
    /// Caminho do relatório. Sem ele: `<primeira saída>.relatorio.md`.
    pub relatorio: Option<PathBuf>,
    /// Permite substituir saídas que já existem. Os originais nunca são sobrescritos.
    pub sobrescrever: bool,
    /// Semente do sorteio (embaralhamento, ruído, substituição, chave gerada). Só para
    /// testes: sem ela, o sorteio usa entropia do sistema e não pode ser repetido.
    pub semente: Option<u64>,
    /// Chave ou senha da cifragem reversível.
    pub segredo: Segredo,
    /// Avisado a cada etapa concluída, para a interface mostrar o andamento.
    pub progresso: Option<Progresso>,
    /// Idioma do relatório e da receita gravados (D30).
    pub idioma: Idioma,
}

/// Recebe o andamento de uma execução: uma fração de 0,0 (início) a 1,0 (tudo gravado),
/// sempre crescente. É chamado na mesma thread da execução.
#[derive(Clone)]
pub struct Progresso(Arc<dyn Fn(f32) + Send + Sync>);

impl Progresso {
    pub fn new(aviso: impl Fn(f32) + Send + Sync + 'static) -> Self {
        Progresso(Arc::new(aviso))
    }

    fn avisar(&self, feitas: usize, total: usize) {
        (self.0)((feitas as f32 / total.max(1) as f32).min(1.0));
    }
}

impl fmt::Debug for Progresso {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Progresso")
    }
}

impl PartialEq for Progresso {
    fn eq(&self, outro: &Self) -> bool {
        Arc::ptr_eq(&self.0, &outro.0)
    }
}

impl Eq for Progresso {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Modo {
    Tratar,
    Reverter,
}

/// Aplica a receita aos arquivos e grava as saídas, o relatório e a receita usada
/// (`<primeira saída>.receita.toml`, necessária para reverter).
pub fn executar(
    receita: &Receita,
    arquivos: &[ArquivoEntrada],
    opcoes: &Opcoes,
) -> Result<Relatorio, Erro> {
    processar(receita, arquivos, opcoes, Modo::Tratar)
}

/// Recupera os valores originais das colunas com cifragem reversível (D4), usando a
/// receita gravada pelo Executar e a mesma chave ou senha. As demais colunas ficam como
/// estão e são listadas como não recuperáveis.
pub fn reverter(
    receita: &Receita,
    arquivos: &[ArquivoEntrada],
    opcoes: &Opcoes,
) -> Result<Relatorio, Erro> {
    processar(receita, arquivos, opcoes, Modo::Reverter)
}

/// Simula a técnica de uma coluna sobre alguns valores, em memória, sem gravar nada — o
/// "antes → depois" da interface. Devolve o valor resultante de cada entrada (`None` =
/// nulo); valores que a técnica não consegue interpretar ficam como estão.
///
/// Os parâmetros são validados como no [`executar`], com o mesmo erro. A cifragem
/// reversível usa uma chave descartável: o resultado mostra a forma, não o valor que a
/// execução real vai produzir.
pub fn simular(
    coluna: &ConfigColuna,
    tipo: Tipo,
    valores: &[Option<String>],
) -> Result<Vec<Option<String>>, Erro> {
    let mut rng: StdRng = rand::make_rng();
    let mestra = Mestra::aleatoria(&mut rng);
    let mut ctx = Contexto::new(rng, Some(mestra), false);
    // Sem delimitador: na simulação o símbolo de redação não é conferido contra ele.
    let resultados = tecnicas::transformar(coluna, tipo, 0, valores, &mut ctx)?;
    Ok(valores
        .iter()
        .zip(resultados)
        .map(|(antes, r)| match r {
            Resultado::Manter => antes.clone(),
            Resultado::Trocar(depois) => depois,
        })
        .collect())
}

fn processar(
    receita: &Receita,
    arquivos: &[ArquivoEntrada],
    opcoes: &Opcoes,
    modo: Modo,
) -> Result<Relatorio, Erro> {
    if arquivos.is_empty() {
        return Err(Erro::SemArquivos);
    }
    // Etapas: ler, transformar e gravar cada arquivo; por fim, relatório e receita.
    let total = 3 * arquivos.len() + 1;
    let mut feitas = 0;
    let mut avancar = |n: usize| {
        feitas += n;
        if let Some(p) = &opcoes.progresso {
            p.avisar(feitas, total);
        }
    };
    avancar(0);
    let mut rng = match opcoes.semente {
        Some(semente) => StdRng::seed_from_u64(semente),
        None => rand::make_rng(),
    };
    // A chave é conferida antes de qualquer leitura ou gravação.
    let chave = resolver_chave(receita, &opcoes.segredo, modo, &mut rng)?;

    let mut lidos = Vec::with_capacity(arquivos.len());
    for a in arquivos {
        lidos.push(Arquivo::ler(&a.caminho)?);
        avancar(1);
    }
    if modo == Modo::Tratar {
        for coluna in &receita.colunas {
            let existe = lidos
                .iter()
                .flat_map(|l| &l.abas)
                .any(|aba| aba.cabecalho.contains(&coluna.nome));
            if !existe {
                return Err(Erro::ColunaNaoEncontrada(coluna.nome.clone()));
            }
        }
    }

    let saidas: Vec<PathBuf> = arquivos
        .iter()
        .zip(&lidos)
        .map(|(a, l)| {
            let s = resolver_saida(a, opcoes, modo);
            // Planilhas convertidas são gravadas como .xlsx (D49).
            match l.extensao_saida {
                Some(ext) => s.with_extension(ext),
                None => s,
            }
        })
        .collect();
    let caminho_relatorio = opcoes
        .relatorio
        .clone()
        .unwrap_or_else(|| ao_lado(&saidas[0], ".relatorio.md"));
    let caminho_receita = (modo == Modo::Tratar).then(|| ao_lado(&saidas[0], ".receita.toml"));
    let extras: Vec<&Path> = [
        Some(caminho_relatorio.as_path()),
        caminho_receita.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect();
    validar_destinos(arquivos, &saidas, &extras, opcoes.sobrescrever)?;

    let mut ctx = Contexto::new(rng, chave.mestra, modo == Modo::Reverter);
    let mut preparados = Vec::with_capacity(arquivos.len());
    for (i, a) in arquivos.iter().enumerate() {
        preparados.push(preparar(
            receita,
            &a.caminho,
            &lidos[i],
            saidas[i].clone(),
            &mut ctx,
            modo,
        )?);
        avancar(1);
    }

    for (bytes, info) in &preparados {
        std::fs::write(&info.saida, bytes).map_err(|e| Erro::io(&info.saida, e))?;
        avancar(1);
    }
    let relatorio = Relatorio {
        arquivos: preparados.into_iter().map(|(_, info)| info).collect(),
        caminho: caminho_relatorio,
        receita: caminho_receita,
        chave_gerada: chave.gerada,
        reversao: modo == Modo::Reverter,
        idioma: opcoes.idioma,
    };
    std::fs::write(&relatorio.caminho, relatorio.markdown())
        .map_err(|e| Erro::io(&relatorio.caminho, e))?;
    if let Some(caminho) = &relatorio.receita {
        let usada = Receita {
            idioma: Some(opcoes.idioma),
            cifra: chave.cifra,
            ..receita.clone()
        };
        std::fs::write(caminho, usada.para_toml()).map_err(|e| Erro::io(caminho, e))?;
    }
    avancar(1);
    Ok(relatorio)
}

struct ChaveResolvida {
    mestra: Option<Mestra>,
    /// Seção `[cifra]` da receita gravada (Executar).
    cifra: Option<CifraReceita>,
    gerada: Option<ChaveGerada>,
}

fn resolver_chave(
    receita: &Receita,
    segredo: &Segredo,
    modo: Modo,
    rng: &mut StdRng,
) -> Result<ChaveResolvida, Erro> {
    let usa_cifra = receita
        .colunas
        .iter()
        .any(|c| c.tecnica == NomeTecnica::CifraReversivel);
    let anterior = receita.cifra.as_ref();

    if modo == Modo::Reverter {
        let cifra = anterior.ok_or(Erro::ReceitaSemCifra)?;
        let mestra = match (segredo, cifra.modo) {
            (Segredo::GerarChave, _) => return Err(Erro::SegredoAusente),
            (Segredo::Chave(t), ModoChave::Chave) => {
                Mestra::de_texto(t).ok_or(Erro::ChaveInvalida)?
            }
            (Segredo::Senha(s), ModoChave::Senha) => mestra_de_senha(s, cifra)?.0,
            (Segredo::Chave(_), ModoChave::Senha) => {
                return Err(Erro::ModoDeSegredo {
                    esperado: "uma senha",
                });
            }
            (Segredo::Senha(_), ModoChave::Chave) => {
                return Err(Erro::ModoDeSegredo {
                    esperado: "uma chave",
                });
            }
        };
        if mestra.verificador() != cifra.verificador {
            return Err(Erro::SegredoIncorreto);
        }
        return Ok(ChaveResolvida {
            mestra: Some(mestra),
            cifra: None,
            gerada: None,
        });
    }

    if !usa_cifra {
        return Ok(ChaveResolvida {
            mestra: None,
            cifra: None,
            gerada: None,
        });
    }
    let (mestra, mut cifra, gerada) = match segredo {
        Segredo::GerarChave => {
            let m = Mestra::aleatoria(rng);
            let texto = m.texto();
            (m, base_cifra(ModoChave::Chave), Some(ChaveGerada(texto)))
        }
        Segredo::Chave(t) => {
            let m = Mestra::de_texto(t).ok_or(Erro::ChaveInvalida)?;
            if let Some(c) = anterior.filter(|c| c.modo == ModoChave::Chave)
                && c.verificador != m.verificador()
            {
                return Err(Erro::SegredoIncorreto);
            }
            (m, base_cifra(ModoChave::Chave), None)
        }
        Segredo::Senha(s) => {
            // Reaproveita o sal da receita anterior (mesma senha → mesma chave entre
            // execuções, D13); senão, sorteia um novo.
            let base = match anterior.filter(|c| c.modo == ModoChave::Senha && c.sal.is_some()) {
                Some(c) => c.clone(),
                None => {
                    let mut sal = [0u8; 16];
                    rand::Rng::fill_bytes(rng, &mut sal);
                    CifraReceita {
                        sal: Some(cifra::sal_hex(&sal)),
                        memoria_kib: Some(cifra::ARGON2_MEMORIA_KIB),
                        iteracoes: Some(cifra::ARGON2_ITERACOES),
                        paralelismo: Some(cifra::ARGON2_PARALELISMO),
                        ..base_cifra(ModoChave::Senha)
                    }
                }
            };
            let (m, reaproveitada) = mestra_de_senha(s, &base)?;
            if reaproveitada && !base.verificador.is_empty() && base.verificador != m.verificador()
            {
                return Err(Erro::SegredoIncorreto);
            }
            (m, base, None)
        }
    };
    cifra.verificador = mestra.verificador();
    Ok(ChaveResolvida {
        mestra: Some(mestra),
        cifra: Some(cifra),
        gerada,
    })
}

fn base_cifra(modo: ModoChave) -> CifraReceita {
    CifraReceita {
        modo,
        verificador: String::new(),
        sal: None,
        memoria_kib: None,
        iteracoes: None,
        paralelismo: None,
    }
}

/// Deriva a chave da senha com os parâmetros da seção `[cifra]`. Devolve também se a
/// seção já tinha um verificador (ou seja, se a senha precisa conferir).
fn mestra_de_senha(senha: &str, cifra: &CifraReceita) -> Result<(Mestra, bool), Erro> {
    if senha.is_empty() {
        return Err(Erro::SenhaVazia);
    }
    let invalida = || Erro::Receita("parâmetros de senha inválidos na seção [cifra]".into());
    let sal = cifra
        .sal
        .as_deref()
        .and_then(cifra::sal_de_hex)
        .ok_or_else(invalida)?;
    let m = Mestra::de_senha(
        senha,
        &sal,
        cifra.memoria_kib.unwrap_or(cifra::ARGON2_MEMORIA_KIB),
        cifra.iteracoes.unwrap_or(cifra::ARGON2_ITERACOES),
        cifra.paralelismo.unwrap_or(cifra::ARGON2_PARALELISMO),
    )
    .ok_or_else(invalida)?;
    Ok((m, !cifra.verificador.is_empty()))
}

fn preparar(
    receita: &Receita,
    entrada: &Path,
    arquivo: &Arquivo,
    saida: PathBuf,
    ctx: &mut Contexto,
    modo: Modo,
) -> Result<(Vec<u8>, RelatorioArquivo), Erro> {
    let mut mudancas = Vec::new();
    let mut colunas = Vec::new();
    let mut nao_recuperaveis = Vec::new();
    let mut encontradas = HashSet::new();
    // Sem restrição de símbolo de redação fora do CSV.
    let delimitador = arquivo.delimitador.unwrap_or(0);

    for (ai, aba) in arquivo.abas.iter().enumerate() {
        for cfg in &receita.colunas {
            let indices: Vec<usize> = aba
                .cabecalho
                .iter()
                .enumerate()
                .filter(|(_, n)| **n == cfg.nome)
                .map(|(i, _)| i)
                .collect();
            let ci = match indices.as_slice() {
                [] => continue,
                [ci] => *ci,
                _ => {
                    return Err(Erro::ColunaAmbigua {
                        coluna: cfg.nome.clone(),
                        arquivo: entrada.to_path_buf(),
                    });
                }
            };
            encontradas.insert(cfg.nome.as_str());
            if modo == Modo::Reverter && cfg.tecnica != NomeTecnica::CifraReversivel {
                nao_recuperaveis.push(cfg.nome.clone());
                continue;
            }
            if !aba.suportadas[ci] {
                return Err(Erro::ColunaNaoSuportada {
                    coluna: cfg.nome.clone(),
                    arquivo: entrada.to_path_buf(),
                });
            }
            let celulas = &aba.colunas[ci];
            let tipo = cfg.tipo.or(aba.tipos[ci]).unwrap_or_else(|| {
                tipos::inferir(celulas.iter().filter_map(|c| c.valor.as_deref()))
            });
            let valores: Vec<Option<String>> = celulas.iter().map(|c| c.valor.clone()).collect();
            let resultados = tecnicas::transformar(cfg, tipo, delimitador, &valores, ctx)?;

            let (mut tratados, mut nulos, mut ignorados) = (0, 0, 0);
            for (celula, resultado) in celulas.iter().zip(resultados) {
                match resultado {
                    Resultado::Manter if celula.valor.is_none() => nulos += 1,
                    Resultado::Manter => ignorados += 1,
                    Resultado::Trocar(valor) => {
                        mudancas.push(Mudanca {
                            aba: ai,
                            coluna: ci,
                            linha: celula.linha,
                            valor,
                        });
                        tratados += 1;
                    }
                }
            }
            colunas.push(RelatorioColuna {
                nome: cfg.nome.clone(),
                aba: aba.nome.clone(),
                tipo,
                tecnica: cfg.tecnica,
                tratados,
                nulos,
                ignorados,
                colisoes: ctx.colisoes,
                curtos: ctx.curtos,
                curtos_redigidos: cfg.valores_curtos
                    == Some(crate::receita::ValoresCurtos::Redigir),
            });
        }
    }
    let ausentes = receita
        .colunas
        .iter()
        .map(|c| c.nome.clone())
        .filter(|n| !encontradas.contains(n.as_str()))
        .collect();

    let bytes = arquivo.gravar(&mudancas, entrada)?;
    let info = RelatorioArquivo {
        entrada: entrada.to_path_buf(),
        saida,
        codificacao: arquivo.codificacao,
        delimitador: arquivo.delimitador.map(char::from),
        perdas: if mudancas.is_empty() {
            Vec::new()
        } else {
            arquivo.perdas.clone()
        },
        registros: arquivo.registros(),
        colunas,
        ausentes,
        nao_recuperaveis,
    };
    Ok((bytes, info))
}

fn resolver_saida(a: &ArquivoEntrada, opcoes: &Opcoes, modo: Modo) -> PathBuf {
    let base = opcoes.pasta_saida.clone().unwrap_or_else(|| {
        a.caminho
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    });
    match &a.saida {
        Some(s) if s.is_absolute() || s.parent().is_some_and(|p| !p.as_os_str().is_empty()) => {
            s.clone()
        }
        Some(s) => base.join(s),
        None => base.join(nome_padrao(&a.caminho, modo)),
    }
}

fn nome_padrao(entrada: &Path, modo: Modo) -> OsString {
    let radical = entrada.file_stem().unwrap_or_default().to_string_lossy();
    let mut nome = OsString::from(match modo {
        Modo::Tratar => format!("{radical}{SUFIXO_PADRAO}"),
        Modo::Reverter => match radical.strip_suffix(SUFIXO_PADRAO) {
            Some(original) => format!("{original}{SUFIXO_RESTAURADO}"),
            None => format!("{radical}{SUFIXO_RESTAURADO}"),
        },
    });
    if let Some(ext) = entrada.extension() {
        nome.push(".");
        nome.push(ext);
    }
    nome
}

/// `<radical da primeira saída><sufixo>`, na mesma pasta.
fn ao_lado(primeira_saida: &Path, sufixo: &str) -> PathBuf {
    let mut nome = primeira_saida
        .file_stem()
        .unwrap_or_default()
        .to_os_string();
    nome.push(sufixo);
    primeira_saida.with_file_name(nome)
}

/// Forma comparável de um caminho (absoluto; sem diferenciar maiúsculas no Windows).
fn identidade(caminho: &Path) -> PathBuf {
    let absoluto = caminho.canonicalize().unwrap_or_else(|_| {
        let pai = match caminho.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        match (pai.canonicalize(), caminho.file_name()) {
            (Ok(p), Some(nome)) => p.join(nome),
            _ => caminho.to_path_buf(),
        }
    });
    if cfg!(windows) {
        PathBuf::from(absoluto.to_string_lossy().to_lowercase())
    } else {
        absoluto
    }
}

fn validar_destinos(
    arquivos: &[ArquivoEntrada],
    saidas: &[PathBuf],
    extras: &[&Path],
    sobrescrever: bool,
) -> Result<(), Erro> {
    let entradas: HashSet<PathBuf> = arquivos.iter().map(|a| identidade(&a.caminho)).collect();
    let mut vistos = HashSet::new();
    for destino in saidas
        .iter()
        .map(PathBuf::as_path)
        .chain(extras.iter().copied())
    {
        let id = identidade(destino);
        if entradas.contains(&id) {
            return Err(Erro::SaidaIgualEntrada(destino.to_path_buf()));
        }
        if !vistos.insert(id) {
            return Err(Erro::SaidaRepetida(destino.to_path_buf()));
        }
        if destino.exists() && !sobrescrever {
            return Err(Erro::SaidaExiste(destino.to_path_buf()));
        }
    }
    Ok(())
}
