//! Painéis de parâmetros por técnica, na etapa Configurar.
//!
//! Cada técnica editável tem seu módulo com o estado dos campos, a montagem da
//! [`ConfigColuna`] e o desenho dos parâmetros; todas as técnicas do núcleo têm painel.
//! O resto da etapa (bloco expansível, escolha da técnica, "antes → depois", receita)
//! é comum a todas.

pub mod cifra;
mod consistencia;
mod embaralhamento;
mod redacao;
mod ruido;
mod substituicao;
mod temperar;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement as _, SharedString,
    Subscription, WeakEntity, Window,
};
use pii_veil_nucleo::{Categoria, ConfigColuna, NomeTecnica, Substituto, Tipo};

pub use consistencia::Consistencia;

use crate::janela::Janela;
use crate::textos::t;
use crate::ui;

/// O estado dos parâmetros de uma coluna.
pub enum Painel {
    Redacao(redacao::Redacao),
    Embaralhamento,
    Ruido(ruido::Ruido),
    Temperar(temperar::Temperar),
    Substituicao(substituicao::Substituicao),
    CifraReversivel(cifra::CifraReversivel),
    CifraIrreversivel(cifra::CifraIrreversivel),
}

/// Se a técnica se aplica ao tipo da coluna — as mesmas regras do núcleo, para que a
/// interface não ofereça o que ele recusaria (história 14, D53).
pub fn compativel(tecnica: NomeTecnica, tipo: Tipo) -> bool {
    match tecnica {
        NomeTecnica::Redacao | NomeTecnica::Embaralhamento => true,
        NomeTecnica::Ruido | NomeTecnica::Temperar => tipo != Tipo::Texto,
        NomeTecnica::Substituicao
        | NomeTecnica::CifraReversivel
        | NomeTecnica::CifraIrreversivel => matches!(tipo, Tipo::Texto | Tipo::Inteiro),
    }
}

/// As técnicas oferecidas para um tipo de coluna, na ordem do protótipo. Só as
/// compatíveis com o tipo aparecem (história 14).
pub fn oferecidas(tipo: Tipo) -> Vec<NomeTecnica> {
    [
        NomeTecnica::Redacao,
        NomeTecnica::Embaralhamento,
        NomeTecnica::Ruido,
        NomeTecnica::Temperar,
        NomeTecnica::Substituicao,
        NomeTecnica::CifraReversivel,
        NomeTecnica::CifraIrreversivel,
    ]
    .into_iter()
    .filter(|&tecnica| compativel(tecnica, tipo))
    .collect()
}

/// A técnica sugerida ao marcar uma coluna, pelo motivo da suspeita e pelo tipo (como
/// no protótipo): nomes, CPF e CNPJ → substituição; identificador com máscara sugerida
/// → substituição por máscara; datas → temperar; demais números → ruído; texto →
/// redação.
pub fn padrao(coluna: &Coluna) -> NomeTecnica {
    let tecnica = match (coluna.categoria, coluna.tipo) {
        (Some(Categoria::NomePessoa), Tipo::Texto)
        | (Some(Categoria::Cpf | Categoria::Cnpj), _) => NomeTecnica::Substituicao,
        (Some(Categoria::Identificador), _) if coluna.mascara_sugerida.is_some() => {
            NomeTecnica::Substituicao
        }
        (_, Tipo::Texto) => NomeTecnica::Redacao,
        (_, Tipo::Data) => NomeTecnica::Temperar,
        _ => NomeTecnica::Ruido,
    };
    if compativel(tecnica, coluna.tipo) {
        tecnica
    } else {
        NomeTecnica::Redacao
    }
}

pub fn nome(cx: &App, tecnica: NomeTecnica) -> SharedString {
    t(cx, &format!("tec_{}", chave(tecnica)))
}

pub fn dica(cx: &App, tecnica: NomeTecnica) -> SharedString {
    t(cx, &format!("dica_{}", chave(tecnica)))
}

fn chave(tecnica: NomeTecnica) -> &'static str {
    match tecnica {
        NomeTecnica::Redacao => "redacao",
        NomeTecnica::Embaralhamento => "embaralhamento",
        NomeTecnica::Ruido => "ruido",
        NomeTecnica::Temperar => "temperar",
        NomeTecnica::Substituicao => "substituicao",
        NomeTecnica::CifraReversivel => "cifra_reversivel",
        NomeTecnica::CifraIrreversivel => "cifra_irreversivel",
    }
}

/// Uma configuração só com nome e técnica; os parâmetros ficam nos padrões do núcleo.
pub fn config_basica(nome: &str, tecnica: NomeTecnica) -> ConfigColuna {
    ConfigColuna {
        nome: nome.to_string(),
        tecnica,
        tipo: None,
        simbolo: None,
        substituir_por: None,
        valor_fixo: None,
        percentual: None,
        absoluto: None,
        desvio_padrao: None,
        minimo: None,
        maximo: None,
        forma: None,
        multiplo: None,
        arredondamento: None,
        truncar: None,
        fator: None,
        substituto: None,
        consistente: None,
        grupo: None,
        mascara: None,
        valores_curtos: None,
    }
}

/// A ligação de consistência de uma coluna (D37): colunas com a mesma chave recebem o
/// mesmo substituto para o mesmo valor. `None` = coluna sem ligação. Espelha o núcleo:
/// na substituição, sem `grupo` ficam ligadas as de mesmo substituto (e mesma máscara);
/// nas cifragens, sem `grupo` ficam ligadas todas as da mesma cifragem (sub-chave por
/// grupo, D46) — a reversível é sempre consistente.
pub fn ligacao(cfg: &ConfigColuna) -> Option<String> {
    match cfg.tecnica {
        NomeTecnica::Substituicao if cfg.consistente.unwrap_or(true) => {
            let substituto = match cfg.substituto? {
                Substituto::Nome => "nome",
                Substituto::Cpf => "cpf",
                Substituto::Cnpj => "cnpj",
                Substituto::Mascara => "mascara",
            };
            let grupo = cfg.grupo.as_ref().or(cfg.mascara.as_ref());
            Some(format!(
                "substituicao/{substituto}/{}",
                grupo.map_or("", String::as_str)
            ))
        }
        NomeTecnica::CifraReversivel => Some(format!(
            "cifra_reversivel/{}",
            cfg.grupo.as_deref().unwrap_or("")
        )),
        NomeTecnica::CifraIrreversivel if cfg.consistente.unwrap_or(true) => Some(format!(
            "cifra_irreversivel/{}",
            cfg.grupo.as_deref().unwrap_or("")
        )),
        _ => None,
    }
}

/// Número digitado num campo: vazio = não informado; vírgula decimal aceita. O que não
/// é número vira `NaN`, que o núcleo recusa com mensagem clara (em vez de ser ignorado).
pub fn numero(texto: &str) -> Option<f64> {
    let texto = texto.trim();
    if texto.is_empty() {
        return None;
    }
    Some(texto.replace(',', ".").parse().unwrap_or(f64::NAN))
}

/// Número de uma receita para um campo de texto (`5` em vez de `5.0`).
pub fn texto_numero(v: f64) -> String {
    format!("{v}")
}

/// Um campo de texto de painel; cada edição invalida o relatório e refaz o "antes →
/// depois".
pub fn entrada(
    inicial: impl Into<SharedString>,
    placeholder: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut Context<Janela>,
) -> (Entity<InputState>, Subscription) {
    let (inicial, placeholder) = (inicial.into(), placeholder.into());
    let estado = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(inicial)
    });
    let assinatura = cx.subscribe(
        &estado,
        |j: &mut Janela, _, e: &InputEvent, cx: &mut Context<Janela>| {
            if matches!(e, InputEvent::Change) {
                j.config_mudou(cx);
            }
        },
    );
    (estado, assinatura)
}

/// O texto atual de um campo.
pub fn valor(e: &Entity<InputState>, cx: &App) -> String {
    e.read(cx).value().to_string()
}

/// Troca um parâmetro do painel da coluna a partir de um clique (listas de escolha).
pub fn ao_escolher<P: 'static>(
    janela: &WeakEntity<Janela>,
    nome: &str,
    extrair: fn(&mut Painel) -> Option<&mut P>,
    mudar: impl Fn(&mut P) + 'static,
) -> ui::AoEscolher {
    let janela = janela.clone();
    let nome = nome.to_string();
    std::rc::Rc::new(move |_, cx| {
        let _ = janela.update(cx, |j, cx| {
            if let Some(p) = j.painel_mut(&nome).and_then(extrair) {
                mudar(p);
            }
            j.config_mudou(cx);
        });
    })
}

/// Contexto do desenho de um painel: a coluna e o que se sabe dela.
pub struct Coluna<'a> {
    pub nome: &'a str,
    pub tipo: Tipo,
    /// Primeiros valores do arquivo, para escolher padrões (ex.: formato de data).
    pub amostra: &'a [Option<String>],
    /// Motivo da suspeita de PII, para sugerir técnica e substituto.
    pub categoria: Option<Categoria>,
    /// Máscara sugerida por Inspecionar (D45).
    pub mascara_sugerida: Option<&'a str>,
    /// Outras colunas ligadas a esta (D37), como "arquivo › coluna". Preenchido só no
    /// desenho da etapa Configurar.
    pub ligadas: &'a [String],
    /// Cifragem reversível bloqueada em algum arquivo (D19).
    pub bloqueada: bool,
    /// Valores curtos somados em todos os arquivos (D35).
    pub curtos: usize,
}

impl Painel {
    pub fn novo(
        tecnica: NomeTecnica,
        coluna: &Coluna,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Painel {
        Self::criar(tecnica, None, coluna, window, cx)
    }

    pub fn de_receita(
        cfg: &ConfigColuna,
        coluna: &Coluna,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Painel {
        Self::criar(cfg.tecnica, Some(cfg), coluna, window, cx)
    }

    fn criar(
        tecnica: NomeTecnica,
        cfg: Option<&ConfigColuna>,
        coluna: &Coluna,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Painel {
        match tecnica {
            NomeTecnica::Redacao => {
                Painel::Redacao(redacao::Redacao::nova(cfg, coluna, window, cx))
            }
            NomeTecnica::Embaralhamento => Painel::Embaralhamento,
            NomeTecnica::Ruido => Painel::Ruido(ruido::Ruido::novo(cfg, coluna, window, cx)),
            NomeTecnica::Temperar => {
                Painel::Temperar(temperar::Temperar::novo(cfg, coluna, window, cx))
            }
            NomeTecnica::Substituicao => {
                Painel::Substituicao(substituicao::Substituicao::nova(cfg, coluna, window, cx))
            }
            NomeTecnica::CifraReversivel => {
                Painel::CifraReversivel(cifra::CifraReversivel::nova(cfg))
            }
            NomeTecnica::CifraIrreversivel => {
                Painel::CifraIrreversivel(cifra::CifraIrreversivel::nova(cfg))
            }
        }
    }

    pub fn tecnica(&self) -> NomeTecnica {
        match self {
            Painel::Redacao(_) => NomeTecnica::Redacao,
            Painel::Embaralhamento => NomeTecnica::Embaralhamento,
            Painel::Ruido(_) => NomeTecnica::Ruido,
            Painel::Temperar(_) => NomeTecnica::Temperar,
            Painel::Substituicao(_) => NomeTecnica::Substituicao,
            Painel::CifraReversivel(_) => NomeTecnica::CifraReversivel,
            Painel::CifraIrreversivel(_) => NomeTecnica::CifraIrreversivel,
        }
    }

    /// O interruptor "Consistente" do painel, quando a técnica tem um (D13).
    pub fn consistencia_mut(&mut self) -> Option<&mut Consistencia> {
        match self {
            Painel::Substituicao(s) => Some(&mut s.consistencia),
            Painel::CifraReversivel(c) => Some(&mut c.consistencia),
            Painel::CifraIrreversivel(c) => Some(&mut c.consistencia),
            _ => None,
        }
    }

    /// A configuração da coluna para a receita.
    pub fn config(&self, coluna: &Coluna, cx: &App) -> ConfigColuna {
        match self {
            Painel::Redacao(r) => r.config(coluna, cx),
            Painel::Embaralhamento => config_basica(coluna.nome, NomeTecnica::Embaralhamento),
            Painel::Ruido(r) => r.config(coluna, cx),
            Painel::Temperar(r) => r.config(coluna, cx),
            Painel::Substituicao(s) => s.config(coluna, cx),
            Painel::CifraReversivel(c) => c.config(coluna),
            Painel::CifraIrreversivel(c) => c.config(coluna),
        }
    }

    /// Os campos de parâmetros da técnica.
    pub fn render(&self, coluna: &Coluna, cx: &mut Context<Janela>) -> AnyElement {
        match self {
            Painel::Redacao(r) => r.render(coluna, cx).into_any_element(),
            Painel::Embaralhamento => embaralhamento::render(cx).into_any_element(),
            Painel::Ruido(r) => r.render(coluna, cx).into_any_element(),
            Painel::Temperar(r) => r.render(coluna, cx).into_any_element(),
            Painel::Substituicao(s) => s.render(coluna, cx).into_any_element(),
            Painel::CifraReversivel(c) => c.render(coluna, cx).into_any_element(),
            Painel::CifraIrreversivel(c) => c.render(coluna, cx).into_any_element(),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn numeros_digitados() {
        assert_eq!(numero(""), None);
        assert_eq!(numero(" 0,5 "), Some(0.5));
        assert_eq!(numero("-10"), Some(-10.0));
        assert!(numero("abc").is_some_and(f64::is_nan));
    }

    #[test]
    fn so_oferece_tecnicas_compativeis_com_o_tipo() {
        use NomeTecnica::*;
        assert_eq!(
            oferecidas(Tipo::Texto),
            [
                Redacao,
                Embaralhamento,
                Substituicao,
                CifraReversivel,
                CifraIrreversivel
            ]
        );
        assert_eq!(
            oferecidas(Tipo::Inteiro),
            [
                Redacao,
                Embaralhamento,
                Ruido,
                Temperar,
                Substituicao,
                CifraReversivel,
                CifraIrreversivel
            ]
        );
        assert_eq!(
            oferecidas(Tipo::Decimal),
            [Redacao, Embaralhamento, Ruido, Temperar]
        );
        assert_eq!(
            oferecidas(Tipo::Data),
            [Redacao, Embaralhamento, Ruido, Temperar]
        );
    }
}
