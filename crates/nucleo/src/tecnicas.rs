//! As técnicas de tratamento aplicadas a uma coluna inteira.
//!
//! Cada técnica recebe os valores da coluna (`None` = nulo) e devolve, para cada um,
//! se ele fica como está ou é trocado. Nulos nunca deixam de ser nulos por acidente, e
//! valores que não podem ser interpretados no tipo da coluna (vícios, como `31/02/2020`)
//! ficam como estão e são contados no relatório.

use std::collections::HashMap;

use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

use crate::cifra::{self, Cifrador, Mestra};
use crate::mascara;
use crate::receita::{
    Arredondamento, ConfigColuna, FormaTemperar, NomeTecnica, SubstituirPor, Substituto, Truncar,
    ValoresCurtos,
};
use crate::redacao::redigir_texto;
use crate::substituicao::{self, Tabela};
use crate::tipos::{self, Tipo};
use crate::{Erro, datas, numeros};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Resultado {
    /// O campo fica exatamente como está (nulo, ou valor não interpretável).
    Manter,
    /// O campo passa a ter este valor (`None` = nulo).
    Trocar(Option<String>),
}

/// Estado de uma execução: o sorteio e as tabelas de consistência dos grupos de
/// colunas ligadas (D13, D37). Só existe em memória e é descartado ao fim.
pub(crate) struct Contexto {
    rng: StdRng,
    tabelas: HashMap<(Substituto, String), Tabela>,
    /// Chave mestra da cifragem reversível (D17), quando a receita usa essa técnica.
    mestra: Option<Mestra>,
    /// Chave aleatória da cifragem irreversível (D5): nunca sai da memória.
    efemera: Mestra,
    /// Cifradores por (reversível?, grupo) — sub-chave por grupo de colunas (D37).
    cifradores: HashMap<(bool, String), Cifrador>,
    /// Reverter em vez de tratar.
    reverter: bool,
    /// Colisões da última coluna transformada (originais distintos, mesmo substituto).
    pub colisoes: usize,
    /// Valores curtos (< 1 milhão de possibilidades) da última coluna cifrada.
    pub curtos: usize,
}

impl Contexto {
    pub(crate) fn new(mut rng: StdRng, mestra: Option<Mestra>, reverter: bool) -> Self {
        let efemera = Mestra::aleatoria(&mut rng);
        Contexto {
            rng,
            tabelas: HashMap::new(),
            mestra,
            efemera,
            cifradores: HashMap::new(),
            reverter,
            colisoes: 0,
            curtos: 0,
        }
    }
}

pub(crate) fn transformar(
    cfg: &ConfigColuna,
    tipo: Tipo,
    delimitador: u8,
    valores: &[Option<String>],
    ctx: &mut Contexto,
) -> Result<Vec<Resultado>, Erro> {
    checar_parametros(cfg)?;
    ctx.colisoes = 0;
    ctx.curtos = 0;
    match cfg.tecnica {
        NomeTecnica::Redacao => redacao(cfg, tipo, delimitador, valores),
        NomeTecnica::Embaralhamento => Ok(embaralhar(valores, &mut ctx.rng)),
        NomeTecnica::Ruido => ruido(cfg, tipo, valores, &mut ctx.rng),
        NomeTecnica::Temperar => temperar(cfg, tipo, valores),
        NomeTecnica::Substituicao => substituicao(cfg, tipo, valores, ctx),
        NomeTecnica::CifraReversivel => cifra_reversivel(cfg, tipo, valores, ctx),
        NomeTecnica::CifraIrreversivel => cifra_irreversivel(cfg, tipo, valores, ctx),
    }
}

// ------------------------------------------------------------------ parâmetros

fn definidos(cfg: &ConfigColuna) -> [(&'static str, bool); 18] {
    [
        ("simbolo", cfg.simbolo.is_some()),
        ("substituir_por", cfg.substituir_por.is_some()),
        ("valor_fixo", cfg.valor_fixo.is_some()),
        ("percentual", cfg.percentual.is_some()),
        ("absoluto", cfg.absoluto.is_some()),
        ("desvio_padrao", cfg.desvio_padrao.is_some()),
        ("minimo", cfg.minimo.is_some()),
        ("maximo", cfg.maximo.is_some()),
        ("forma", cfg.forma.is_some()),
        ("multiplo", cfg.multiplo.is_some()),
        ("arredondamento", cfg.arredondamento.is_some()),
        ("truncar", cfg.truncar.is_some()),
        ("fator", cfg.fator.is_some()),
        ("substituto", cfg.substituto.is_some()),
        ("consistente", cfg.consistente.is_some()),
        ("grupo", cfg.grupo.is_some()),
        ("mascara", cfg.mascara.is_some()),
        ("valores_curtos", cfg.valores_curtos.is_some()),
    ]
}

fn checar_parametros(cfg: &ConfigColuna) -> Result<(), Erro> {
    let permitidos: &[&str] = match cfg.tecnica {
        NomeTecnica::Redacao => &["simbolo", "substituir_por", "valor_fixo"],
        NomeTecnica::Embaralhamento => &[],
        NomeTecnica::Ruido => &[
            "percentual",
            "absoluto",
            "desvio_padrao",
            "minimo",
            "maximo",
        ],
        NomeTecnica::Temperar => &["forma", "multiplo", "arredondamento", "truncar", "fator"],
        NomeTecnica::Substituicao => &["substituto", "consistente", "grupo", "mascara"],
        NomeTecnica::CifraReversivel => &["grupo", "valores_curtos"],
        NomeTecnica::CifraIrreversivel => &["grupo", "consistente"],
    };
    match definidos(cfg)
        .into_iter()
        .find(|(p, definido)| *definido && !permitidos.contains(p))
    {
        Some((parametro, _)) => Err(Erro::ParametroDeOutraTecnica {
            coluna: cfg.nome.clone(),
            parametro,
            tecnica: cfg.tecnica.nome(),
        }),
        None => Ok(()),
    }
}

fn exigir_numero_ou_data(cfg: &ConfigColuna, tipo: Tipo) -> Result<(), Erro> {
    if tipo == Tipo::Texto {
        return Err(Erro::TecnicaIncompativel {
            coluna: cfg.nome.clone(),
            tecnica: cfg.tecnica.nome(),
            tipo,
        });
    }
    Ok(())
}

fn invalido(cfg: &ConfigColuna, parametro: &'static str, motivo: &'static str) -> Erro {
    Erro::ParametroInvalido {
        coluna: cfg.nome.clone(),
        parametro,
        motivo,
    }
}

fn nao_negativo(cfg: &ConfigColuna, parametro: &'static str, v: f64) -> Result<f64, Erro> {
    if v.is_finite() && v >= 0.0 {
        Ok(v)
    } else {
        Err(invalido(
            cfg,
            parametro,
            "deve ser um número maior ou igual a zero",
        ))
    }
}

/// Aplica `f` a cada valor não nulo; nulos ficam como estão.
fn por_valor(valores: &[Option<String>], mut f: impl FnMut(&str) -> Resultado) -> Vec<Resultado> {
    valores
        .iter()
        .map(|v| v.as_deref().map_or(Resultado::Manter, &mut f))
        .collect()
}

/// Aplica `f` a cada número (ou data, em dias) interpretável.
fn por_numero(
    valores: &[Option<String>],
    tipo: Tipo,
    mut f: impl FnMut(f64) -> f64,
) -> Vec<Resultado> {
    por_valor(valores, |v| {
        if tipo == Tipo::Data {
            match datas::ler(v) {
                Some(d) => Resultado::Trocar(Some(d.escrever(f(d.dias as f64).round() as i64))),
                None => Resultado::Manter,
            }
        } else {
            match numeros::ler(v) {
                Some(n) => Resultado::Trocar(Some(n.escrever(f(n.valor), tipo))),
                None => Resultado::Manter,
            }
        }
    })
}

fn como_numero(v: &str, tipo: Tipo) -> Option<f64> {
    if tipo == Tipo::Data {
        datas::ler(v).map(|d| d.dias as f64)
    } else {
        numeros::ler(v).map(|n| n.valor)
    }
}

// ------------------------------------------------------------------ redação (D8)

fn redacao(
    cfg: &ConfigColuna,
    tipo: Tipo,
    delimitador: u8,
    valores: &[Option<String>],
) -> Result<Vec<Resultado>, Erro> {
    let nao_aplicavel = |parametro| Erro::ParametroNaoAplicavel {
        coluna: cfg.nome.clone(),
        parametro,
        tipo,
    };
    if tipo == Tipo::Texto {
        if cfg.substituir_por.is_some() {
            return Err(nao_aplicavel("substituir_por"));
        }
        if cfg.valor_fixo.is_some() {
            return Err(nao_aplicavel("valor_fixo"));
        }
        let texto = cfg.simbolo.as_deref().unwrap_or("*");
        let mut chars = texto.chars();
        let simbolo = match (chars.next(), chars.next()) {
            (Some(c), None)
                if !c.is_control()
                    && !c.is_whitespace()
                    && c != '"'
                    && c != delimitador as char =>
            {
                c
            }
            _ => {
                return Err(Erro::SimboloInvalido {
                    coluna: cfg.nome.clone(),
                });
            }
        };
        return Ok(por_valor(valores, |v| {
            Resultado::Trocar(Some(redigir_texto(v, simbolo)))
        }));
    }

    if cfg.simbolo.is_some() {
        return Err(nao_aplicavel("simbolo"));
    }
    match cfg.substituir_por.unwrap_or_default() {
        SubstituirPor::Nulo => {
            if cfg.valor_fixo.is_some() {
                return Err(invalido(
                    cfg,
                    "valor_fixo",
                    "só se aplica com substituir_por = \"fixo\"",
                ));
            }
            Ok(por_valor(valores, |_| Resultado::Trocar(None)))
        }
        SubstituirPor::Fixo => {
            let fixo = cfg
                .valor_fixo
                .clone()
                .unwrap_or_else(|| valor_fixo_padrao(tipo, valores));
            if !tipos::compativel(&fixo, tipo) {
                return Err(Erro::ValorFixoInvalido {
                    coluna: cfg.nome.clone(),
                    tipo,
                });
            }
            Ok(por_valor(valores, |_| {
                Resultado::Trocar(Some(fixo.clone()))
            }))
        }
    }
}

/// `0` para números; para datas, 01/01/1900 no mesmo formato usado pela coluna.
fn valor_fixo_padrao(tipo: Tipo, valores: &[Option<String>]) -> String {
    match tipo {
        Tipo::Data => {
            let formato_br = valores
                .iter()
                .flatten()
                .next()
                .is_some_and(|v| v.contains('/'));
            if formato_br {
                "01/01/1900"
            } else {
                "1900-01-01"
            }
            .to_string()
        }
        _ => "0".to_string(),
    }
}

// ------------------------------------------------------------------ embaralhamento (D7)

fn embaralhar(valores: &[Option<String>], rng: &mut StdRng) -> Vec<Resultado> {
    let posicoes: Vec<usize> = (0..valores.len())
        .filter(|&i| valores[i].is_some())
        .collect();
    let mut sorteio: Vec<String> = posicoes
        .iter()
        .filter_map(|&i| valores[i].clone())
        .collect();
    sorteio.shuffle(rng);
    let mut saida = vec![Resultado::Manter; valores.len()];
    for (i, v) in posicoes.into_iter().zip(sorteio) {
        saida[i] = Resultado::Trocar(Some(v));
    }
    saida
}

// ------------------------------------------------------------------ ruído (D9, D20)

#[derive(Clone, Copy)]
enum Intensidade {
    Percentual(f64),
    Absoluto(f64),
    DesvioPadrao(f64),
}

fn normal(rng: &mut StdRng) -> f64 {
    // Box–Muller.
    let u1 = 1.0 - rng.random::<f64>();
    let u2 = rng.random::<f64>();
    (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
}

fn ruido(
    cfg: &ConfigColuna,
    tipo: Tipo,
    valores: &[Option<String>],
    rng: &mut StdRng,
) -> Result<Vec<Resultado>, Erro> {
    exigir_numero_ou_data(cfg, tipo)?;
    let opcoes = [
        (cfg.percentual, "percentual"),
        (cfg.absoluto, "absoluto"),
        (cfg.desvio_padrao, "desvio_padrao"),
    ];
    let escolhidas: Vec<(f64, &'static str)> = opcoes
        .iter()
        .filter_map(|(v, nome)| v.map(|v| (v, *nome)))
        .collect();
    let (quanto, nome) = match escolhidas.as_slice() {
        [unica] => *unica,
        [] => {
            return Err(Erro::ParametroObrigatorio {
                coluna: cfg.nome.clone(),
                parametro: "de intensidade: percentual, absoluto ou desvio_padrao",
            });
        }
        _ => {
            return Err(invalido(
                cfg,
                "percentual/absoluto/desvio_padrao",
                "informe apenas um deles",
            ));
        }
    };
    let quanto = nao_negativo(cfg, nome, quanto)?;
    let intensidade = match nome {
        "percentual" => Intensidade::Percentual(quanto),
        "absoluto" => Intensidade::Absoluto(quanto),
        _ => Intensidade::DesvioPadrao(quanto),
    };
    if tipo == Tipo::Data {
        let nao_aplicavel = |parametro| Erro::ParametroNaoAplicavel {
            coluna: cfg.nome.clone(),
            parametro,
            tipo,
        };
        if matches!(intensidade, Intensidade::Percentual(_)) {
            return Err(nao_aplicavel("percentual"));
        }
        if cfg.minimo.is_some() {
            return Err(nao_aplicavel("minimo"));
        }
        if cfg.maximo.is_some() {
            return Err(nao_aplicavel("maximo"));
        }
    }
    for (limite, parametro) in [(cfg.minimo, "minimo"), (cfg.maximo, "maximo")] {
        if limite.is_some_and(|v| !v.is_finite()) {
            return Err(invalido(cfg, parametro, "deve ser um número"));
        }
    }
    if let (Some(min), Some(max)) = (cfg.minimo, cfg.maximo)
        && min > max
    {
        return Err(invalido(cfg, "minimo", "é maior que o máximo"));
    }
    let (minimo, maximo) = (cfg.minimo, cfg.maximo);

    Ok(por_numero(valores, tipo, |x| {
        let desvio = match intensidade {
            Intensidade::Percentual(p) => x.abs() * p / 100.0 * rng.random_range(-1.0..=1.0),
            Intensidade::Absoluto(a) => a * rng.random_range(-1.0..=1.0),
            Intensidade::DesvioPadrao(s) => s * normal(rng),
        };
        let mut y = x + desvio;
        if tipo == Tipo::Inteiro {
            y = y.round();
        }
        if let Some(min) = minimo {
            y = y.max(min);
        }
        if let Some(max) = maximo {
            y = y.min(max);
        }
        y
    }))
}

// ------------------------------------------------------------------ temperar (D10, D21)

fn temperar(
    cfg: &ConfigColuna,
    tipo: Tipo,
    valores: &[Option<String>],
) -> Result<Vec<Resultado>, Erro> {
    exigir_numero_ou_data(cfg, tipo)?;
    let forma = cfg.forma.ok_or_else(|| Erro::ParametroObrigatorio {
        coluna: cfg.nome.clone(),
        parametro: "forma (\"precisao\", \"dispersao\" ou \"peso\")",
    })?;
    let data = tipo == Tipo::Data;
    let usados: &[&str] = match (forma, data) {
        (FormaTemperar::Precisao, false) => &["multiplo", "arredondamento"],
        (FormaTemperar::Precisao, true) => &["truncar"],
        _ => &["fator"],
    };
    for (parametro, definido) in definidos(cfg) {
        if definido
            && ["multiplo", "arredondamento", "truncar", "fator"].contains(&parametro)
            && !usados.contains(&parametro)
        {
            return Err(invalido(
                cfg,
                parametro,
                "não se aplica a esta forma de temperar ou a este tipo de coluna",
            ));
        }
    }
    let fator = || {
        cfg.fator
            .ok_or_else(|| Erro::ParametroObrigatorio {
                coluna: cfg.nome.clone(),
                parametro: "fator",
            })
            .and_then(|f| nao_negativo(cfg, "fator", f))
    };

    match forma {
        FormaTemperar::Precisao if data => {
            let ano = match cfg.truncar {
                Some(Truncar::Ano) => true,
                Some(Truncar::Mes) => false,
                None => {
                    return Err(Erro::ParametroObrigatorio {
                        coluna: cfg.nome.clone(),
                        parametro: "truncar (\"mes\" ou \"ano\")",
                    });
                }
            };
            Ok(por_numero(valores, tipo, |dias| {
                datas::truncar(dias as i64, ano) as f64
            }))
        }
        FormaTemperar::Precisao => {
            let multiplo = cfg.multiplo.ok_or_else(|| Erro::ParametroObrigatorio {
                coluna: cfg.nome.clone(),
                parametro: "multiplo",
            })?;
            if !(multiplo.is_finite() && multiplo > 0.0) {
                return Err(invalido(
                    cfg,
                    "multiplo",
                    "deve ser um número maior que zero",
                ));
            }
            let abaixo = cfg.arredondamento.unwrap_or_default() == Arredondamento::Abaixo;
            Ok(por_numero(valores, tipo, |x| {
                let q = x / multiplo;
                (if abaixo { q.floor() } else { q.round() }) * multiplo
            }))
        }
        FormaTemperar::Dispersao => {
            let f = fator()?;
            let numeros: Vec<f64> = valores
                .iter()
                .flatten()
                .filter_map(|v| como_numero(v, tipo))
                .collect();
            let media = numeros.iter().sum::<f64>() / numeros.len().max(1) as f64;
            Ok(por_numero(valores, tipo, |x| media + (x - media) * f))
        }
        FormaTemperar::Peso => {
            if data {
                return Err(Erro::ParametroNaoAplicavel {
                    coluna: cfg.nome.clone(),
                    parametro: "forma = \"peso\"",
                    tipo,
                });
            }
            let f = fator()?;
            Ok(por_numero(valores, tipo, |x| x * f))
        }
    }
}

// ------------------------------------------------------------------ substituição (D6)

fn substituicao(
    cfg: &ConfigColuna,
    tipo: Tipo,
    valores: &[Option<String>],
    ctx: &mut Contexto,
) -> Result<Vec<Resultado>, Erro> {
    let substituto = cfg.substituto.ok_or_else(|| Erro::ParametroObrigatorio {
        coluna: cfg.nome.clone(),
        parametro: "substituto (\"nome\", \"cpf\", \"cnpj\" ou \"mascara\")",
    })?;
    let mascara = match (substituto, cfg.mascara.as_deref()) {
        (Substituto::Mascara, Some(texto)) => {
            Some(mascara::interpretar(texto).map_err(|motivo| invalido(cfg, "mascara", motivo))?)
        }
        (Substituto::Mascara, None) => {
            return Err(Erro::ParametroObrigatorio {
                coluna: cfg.nome.clone(),
                parametro: "mascara (ex.: \"#######A\")",
            });
        }
        (_, Some(_)) => {
            return Err(invalido(
                cfg,
                "mascara",
                "só se aplica com substituto = \"mascara\"",
            ));
        }
        (_, None) => None,
    };
    if substituto == Substituto::Nome && tipo != Tipo::Texto {
        return Err(Erro::ParametroNaoAplicavel {
            coluna: cfg.nome.clone(),
            parametro: "substituto = \"nome\"",
            tipo,
        });
    }
    if matches!(tipo, Tipo::Decimal | Tipo::Data) {
        return Err(Erro::TecnicaIncompativel {
            coluna: cfg.nome.clone(),
            tecnica: cfg.tecnica.nome(),
            tipo,
        });
    }
    let consistente = cfg.consistente.unwrap_or(true);
    if !consistente && cfg.grupo.is_some() {
        return Err(invalido(
            cfg,
            "grupo",
            "só se aplica com consistente = true",
        ));
    }
    let inteiro = tipo == Tipo::Inteiro;
    let Contexto {
        rng,
        tabelas,
        colisoes,
        ..
    } = ctx;
    let mut tabela = consistente.then(|| {
        tabelas
            // Sem grupo explícito: colunas com o mesmo substituto ficam ligadas (D37);
            // com máscara, só as que usam a mesma máscara.
            .entry((
                substituto,
                cfg.grupo
                    .clone()
                    .or_else(|| cfg.mascara.clone())
                    .unwrap_or_default(),
            ))
            .or_default()
    });
    Ok(por_valor(valores, |v| {
        let (novo, colidiu) = substituicao::substituir(
            v,
            substituto,
            mascara.as_ref(),
            inteiro,
            tabela.as_deref_mut(),
            rng,
        );
        *colisoes += usize::from(colidiu);
        Resultado::Trocar(Some(novo))
    }))
}

// ------------------------------------------------------------------ cifragem (D4, D5)

fn exigir_texto_ou_inteiro(cfg: &ConfigColuna, tipo: Tipo) -> Result<bool, Erro> {
    match tipo {
        Tipo::Texto => Ok(false),
        Tipo::Inteiro => Ok(true),
        _ => Err(Erro::TecnicaIncompativel {
            coluna: cfg.nome.clone(),
            tecnica: cfg.tecnica.nome(),
            tipo,
        }),
    }
}

fn cifra_reversivel(
    cfg: &ConfigColuna,
    tipo: Tipo,
    valores: &[Option<String>],
    ctx: &mut Contexto,
) -> Result<Vec<Resultado>, Erro> {
    let inteiro = exigir_texto_ou_inteiro(cfg, tipo)?;
    let Contexto {
        mestra,
        cifradores,
        reverter,
        curtos,
        ..
    } = ctx;
    let mestra = mestra.as_ref().ok_or(Erro::SegredoAusente)?;
    let presentes: Vec<&str> = valores.iter().flatten().map(String::as_str).collect();
    let n_curtos = presentes
        .iter()
        .filter(|v| cifra::curto(v, inteiro))
        .count();
    if !*reverter && n_curtos * 2 > presentes.len() {
        return Err(Erro::DominioPequeno {
            coluna: cfg.nome.clone(),
        });
    }
    let grupo = cfg.grupo.clone().unwrap_or_default();
    let cifrador = cifradores
        .entry((true, grupo.clone()))
        .or_insert_with(|| Cifrador::new(mestra, &grupo));
    let redigir_curtos = cfg.valores_curtos.unwrap_or_default() == ValoresCurtos::Redigir;
    Ok(por_valor(valores, |v| {
        if *reverter {
            return Resultado::Trocar(Some(cifrador.decifrar(v, inteiro)));
        }
        if cifra::curto(v, inteiro) {
            *curtos += 1;
            if redigir_curtos {
                return Resultado::Trocar(Some(redigir_texto(v, '*')));
            }
        }
        Resultado::Trocar(Some(cifrador.cifrar(v, inteiro)))
    }))
}

fn cifra_irreversivel(
    cfg: &ConfigColuna,
    tipo: Tipo,
    valores: &[Option<String>],
    ctx: &mut Contexto,
) -> Result<Vec<Resultado>, Erro> {
    let inteiro = exigir_texto_ou_inteiro(cfg, tipo)?;
    let consistente = cfg.consistente.unwrap_or(true);
    if !consistente && cfg.grupo.is_some() {
        return Err(invalido(
            cfg,
            "grupo",
            "só se aplica com consistente = true",
        ));
    }
    let Contexto {
        rng,
        efemera,
        cifradores,
        ..
    } = ctx;
    if !consistente {
        return Ok(por_valor(valores, |v| {
            Resultado::Trocar(Some(cifra::aleatorio(v, inteiro, rng)))
        }));
    }
    let grupo = cfg.grupo.clone().unwrap_or_default();
    let cifrador = cifradores
        .entry((false, grupo.clone()))
        .or_insert_with(|| Cifrador::new(efemera, &grupo));
    Ok(por_valor(valores, |v| {
        Resultado::Trocar(Some(cifrador.cifrar(v, inteiro)))
    }))
}
