//! A janela do assistente (D36): barra superior, etapas Abrir → Prévia → Configurar →
//! Executar → Relatório e o modo Reverter.
//!
//! A configuração é por **nome de coluna**, valendo em todos os arquivos abertos, como
//! a receita (D37, D50).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{InputEvent, InputState},
    notification::Notification,
    table::TableState,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pii_veil_nucleo::{
    ArquivoEntrada, Erro, Idioma, InspecaoArquivo, ModoChave, Opcoes, Progresso, Receita,
    Relatorio, Segredo, Suspeita, Tipo, VERSAO_RECEITA,
};

use crate::erros;
use crate::paleta::{self, paleta};
use crate::preferencias::{Preferencias, Tema};
use crate::tecnicas::{self, Painel};
use crate::telas::chave::EstadoChave;
use crate::telas::executar::EscolhaChave;
use crate::telas::previa::TabelaPrevia;
use crate::telas::reverter::Reversao;
use crate::textos::{Lingua, idioma, t, tf};
use crate::ui::{self, Opcao};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    Tratar,
    Reverter,
}

pub const PASSOS: [&str; 5] = [
    "passo_abrir",
    "passo_previa",
    "passo_configurar",
    "passo_executar",
    "passo_relatorio",
];

pub struct ArquivoAberto {
    pub inspecao: InspecaoArquivo,
    pub tamanho: u64,
    pub tabela: Entity<TableState<TabelaPrevia>>,
    /// Nome do arquivo de saída; vazio = nome padrão (D24).
    pub saida: Entity<InputState>,
}

impl ArquivoAberto {
    pub fn nome(&self) -> String {
        nome_arquivo(&self.inspecao.caminho)
    }

    /// Planilha que será regravada (tem inventário de perdas).
    pub fn e_planilha(&self) -> bool {
        !self.inspecao.perdas.is_empty()
    }
}

pub fn nome_arquivo(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string())
}

/// Configuração de uma coluna, identificada pelo nome em todos os arquivos (D37).
pub struct Coluna {
    pub marcada: bool,
    /// Bloco expansível aberto na etapa Configurar.
    pub aberta: bool,
    /// Tipo na primeira ocorrência.
    pub tipo: Tipo,
    pub suspeita: Option<Suspeita>,
    /// Os 3 primeiros valores da primeira ocorrência (o "antes → depois").
    pub amostra: Vec<Option<String>>,
    /// Máscara sugerida por Inspecionar na primeira ocorrência (D45).
    pub mascara_sugerida: Option<String>,
    /// Cifragem reversível bloqueada em algum arquivo (D19).
    pub bloqueada: bool,
    /// Valores curtos somados em todos os arquivos (D35).
    pub curtos: usize,
    pub painel: Painel,
}

impl Coluna {
    pub fn contexto<'a>(&'a self, nome: &'a str) -> tecnicas::Coluna<'a> {
        tecnicas::Coluna {
            nome,
            tipo: self.tipo,
            amostra: &self.amostra,
            categoria: self.suspeita.map(|s| s.categoria),
            mascara_sugerida: self.mascara_sugerida.as_deref(),
            ligadas: &[],
            bloqueada: self.bloqueada,
            curtos: self.curtos,
        }
    }
}

pub struct Execucao {
    /// Fração concluída (bits de um `f32`), escrita pela thread da execução.
    pub progresso: Arc<AtomicU32>,
    _tique: Task<()>,
}

impl Execucao {
    /// Começa a acompanhar uma execução: o núcleo escreve no [`Progresso`] devolvido e a
    /// tela é redesenhada enquanto ela anda.
    fn iniciar(cx: &mut Context<Janela>) -> (Execucao, Progresso) {
        let progresso = Arc::new(AtomicU32::new(0));
        let escrita = progresso.clone();
        let tique = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        (
            Execucao {
                progresso,
                _tique: tique,
            },
            Progresso::new(move |f| escrita.store(f.to_bits(), Ordering::Relaxed)),
        )
    }
}

pub struct Janela {
    pub modo: Modo,
    pub passo: usize,
    pub arquivos: Vec<ArquivoAberto>,
    /// Arquivos sendo inspecionados em segundo plano.
    pub abrindo: usize,
    pub xlsx_ciente: bool,
    /// Arquivo na aba da Prévia.
    pub ativo: usize,
    pub colunas: HashMap<String, Coluna>,
    pub pasta: Entity<InputState>,
    pub execucao: Option<Execucao>,
    pub relatorio: Option<Relatorio>,
    /// A receita carregada, enquanto ela define o tratamento (D50): arquivos abertos
    /// depois seguem as colunas dela, e a seção `[cifra]` dela vai para a execução.
    receita_carregada: Option<Receita>,
    pub erro: Option<SharedString>,
    pub preferencias: Preferencias,
    /// Chave gerada ou senha da cifragem reversível (D17).
    pub escolha_chave: EscolhaChave,
    /// A chave gerada, exibida uma única vez.
    pub chave: EstadoChave,
    pub reversao: Reversao,
    rolagem: ScrollHandle,
    /// Semente do "antes → depois", sorteada ao abrir: a prévia só muda quando a
    /// configuração muda, não a cada redesenho.
    pub semente_previa: u64,
    _assinaturas: Vec<Subscription>,
}

impl Janela {
    pub fn new(preferencias: Preferencias, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pasta = cx.new(|cx| InputState::new(window, cx));
        let mut assinaturas =
            vec![
                cx.subscribe(&pasta, |j: &mut Janela, _, e: &InputEvent, cx| {
                    if matches!(e, InputEvent::Change) {
                        j.config_mudou(cx);
                    }
                }),
            ];
        // D29: sem escolha gravada, acompanha o tema do Windows também durante o uso.
        assinaturas.push(cx.observe_window_appearance(window, |j, window, cx| {
            if j.preferencias.tema.is_none() {
                let escuro = matches!(
                    window.appearance(),
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                );
                paleta::aplicar(escuro, window, cx);
            }
        }));
        // Ao sair, a chave não fica na área de transferência (D32).
        assinaturas.push(cx.on_app_quit(|j: &mut Janela, cx| {
            j.apagar_copia(cx);
            async {}
        }));
        let escolha_chave = EscolhaChave::nova(window, cx);
        let reversao = Reversao::nova(window, cx);
        let mut janela = Janela {
            modo: Modo::Tratar,
            passo: 0,
            arquivos: Vec::new(),
            abrindo: 0,
            xlsx_ciente: false,
            ativo: 0,
            colunas: HashMap::new(),
            pasta,
            execucao: None,
            relatorio: None,
            receita_carregada: None,
            erro: None,
            preferencias,
            escolha_chave,
            chave: EstadoChave::default(),
            reversao,
            rolagem: ScrollHandle::new(),
            semente_previa: {
                use std::hash::{BuildHasher, Hasher};
                std::collections::hash_map::RandomState::new()
                    .build_hasher()
                    .finish()
            },
            _assinaturas: assinaturas,
        };
        janela.atualizar_placeholders(window, cx);
        janela
    }

    // ------------------------------------------------------------ etapas

    /// A etapa mais adiantada disponível (`maxStep` do protótipo).
    pub fn passo_maximo(&self) -> usize {
        let planilha_sem_aviso =
            self.arquivos.iter().any(ArquivoAberto::e_planilha) && !self.xlsx_ciente;
        if self.arquivos.is_empty() || planilha_sem_aviso {
            0
        } else if !self.colunas.values().any(|c| c.marcada) {
            1
        } else if self.relatorio.is_none() {
            3
        } else {
            4
        }
    }

    pub fn ir_para(&mut self, passo: usize, cx: &mut Context<Self>) {
        if passo <= self.passo_maximo() {
            if passo != self.passo {
                self.rolar_ao_topo();
            }
            self.passo = passo;
            self.erro = None;
            cx.notify();
        }
    }

    fn rolar_ao_topo(&self) {
        self.rolagem.set_offset(point(px(0.), px(0.)));
    }

    /// Qualquer mudança na configuração invalida o relatório anterior.
    pub fn config_mudou(&mut self, cx: &mut Context<Self>) {
        self.relatorio = None;
        self.passo = self.passo.min(self.passo_maximo());
        cx.notify();
    }

    pub fn painel_mut(&mut self, nome: &str) -> Option<&mut Painel> {
        self.colunas.get_mut(nome).map(|c| &mut c.painel)
    }

    /// Nomes das colunas na ordem dos arquivos (primeira ocorrência).
    pub fn nomes_em_ordem(&self) -> Vec<String> {
        let mut vistos = std::collections::HashSet::new();
        let mut nomes = Vec::new();
        for a in &self.arquivos {
            for c in &a.inspecao.colunas {
                if vistos.insert(c.nome.as_str()) {
                    nomes.push(c.nome.clone());
                }
            }
        }
        nomes
    }

    // ------------------------------------------------------------ arquivos

    pub fn procurar_arquivos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(caminhos))) = rx.await {
                let _ = this.update_in(cx, |j, window, cx| j.abrir(caminhos, window, cx));
            }
        })
        .detach();
    }

    /// Inspeciona cada arquivo em segundo plano (arquivos grandes não travam a tela).
    pub fn abrir(&mut self, caminhos: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        for caminho in caminhos {
            let repetido = self
                .arquivos
                .iter()
                .any(|a| mesmo_arquivo(&a.inspecao.caminho, &caminho));
            if repetido {
                let msg = tf(
                    cx,
                    "arquivo_repetido",
                    &[("arquivo", &nome_arquivo(&caminho))],
                );
                window.push_notification(Notification::warning(msg), cx);
                continue;
            }
            self.abrindo += 1;
            let c = caminho.clone();
            let tarefa = cx.background_spawn(async move {
                let tamanho = std::fs::metadata(&c).map(|m| m.len()).unwrap_or(0);
                (pii_veil_nucleo::inspecionar(&[c]), tamanho)
            });
            cx.spawn_in(window, async move |this, cx| {
                let (resultado, tamanho) = tarefa.await;
                let _ = this.update_in(cx, |j, window, cx| {
                    j.abrindo -= 1;
                    match resultado {
                        Ok(mut i) => j.adicionar(i.arquivos.remove(0), tamanho, window, cx),
                        Err(e) => {
                            let msg = erros::mensagem(cx, &e);
                            window.push_notification(Notification::error(msg), cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    fn adicionar(
        &mut self,
        inspecao: InspecaoArquivo,
        tamanho: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for c in &inspecao.colunas {
            if self.colunas.contains_key(&c.nome) {
                continue;
            }
            let amostra = c.valores.primeiros(3);
            let ctx = tecnicas::Coluna {
                nome: &c.nome,
                tipo: c.tipo,
                amostra: &amostra,
                categoria: c.suspeita.map(|s| s.categoria),
                mascara_sugerida: c.mascara_sugerida.as_deref(),
                ligadas: &[],
                bloqueada: c.cifra_reversivel_bloqueada,
                curtos: c.valores_curtos,
            };
            // Com uma receita carregada, as colunas dela mandam (D50): a coluna de mesmo
            // nome recebe a configuração da receita, e nenhuma outra é pré-marcada.
            let da_receita = self
                .receita_carregada
                .as_ref()
                .map(|r| r.colunas.iter().find(|cfg| cfg.nome == c.nome));
            let (painel, marcada) = match da_receita {
                Some(Some(cfg)) => (Painel::de_receita(cfg, &ctx, window, cx), true),
                Some(None) => (
                    Painel::novo(tecnicas::padrao(&ctx), &ctx, window, cx),
                    false,
                ),
                None => (
                    Painel::novo(tecnicas::padrao(&ctx), &ctx, window, cx),
                    c.suspeita.is_some(),
                ),
            };
            self.colunas.insert(
                c.nome.clone(),
                Coluna {
                    marcada,
                    aberta: true,
                    tipo: c.tipo,
                    suspeita: c.suspeita,
                    amostra,
                    mascara_sugerida: c.mascara_sugerida.clone(),
                    bloqueada: false,
                    curtos: 0,
                    painel,
                },
            );
        }
        let janela = cx.entity().downgrade();
        let delegado = TabelaPrevia::new(janela, inspecao.colunas.clone(), self.marcadas());
        let tabela = cx.new(|cx| TableState::new(delegado, window, cx));
        let saida = cx.new(|cx| InputState::new(window, cx));
        self._assinaturas.push(
            cx.subscribe(&saida, |j: &mut Janela, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    j.config_mudou(cx);
                }
            }),
        );
        self.arquivos.push(ArquivoAberto {
            inspecao,
            tamanho,
            tabela,
            saida,
        });
        self.somar_dominios();
        self.sincronizar_tabelas(cx);
        self.atualizar_placeholders(window, cx);
        self.config_mudou(cx);
    }

    pub fn remover(&mut self, indice: usize, cx: &mut Context<Self>) {
        if indice >= self.arquivos.len() {
            return;
        }
        self.arquivos.remove(indice);
        if self.arquivos.is_empty() {
            // Sem arquivos, recomeça: os próximos voltam a ter as suspeitas pré-marcadas.
            self.receita_carregada = None;
        }
        let nomes: std::collections::HashSet<String> = self.nomes_em_ordem().into_iter().collect();
        self.colunas.retain(|n, _| nomes.contains(n));
        self.somar_dominios();
        if !self.arquivos.iter().any(ArquivoAberto::e_planilha) {
            self.xlsx_ciente = false;
        }
        self.ativo = self.ativo.min(self.arquivos.len().saturating_sub(1));
        self.config_mudou(cx);
    }

    /// Bloqueio (D19) e valores curtos (D35) de cada coluna, somando todos os arquivos
    /// em que ela aparece: a configuração vale para todos (D50).
    fn somar_dominios(&mut self) {
        for c in self.colunas.values_mut() {
            c.bloqueada = false;
            c.curtos = 0;
        }
        for a in &self.arquivos {
            for i in &a.inspecao.colunas {
                if let Some(c) = self.colunas.get_mut(&i.nome) {
                    c.bloqueada |= i.cifra_reversivel_bloqueada;
                    c.curtos += i.valores_curtos;
                }
            }
        }
    }

    fn marcadas(&self) -> std::collections::HashSet<String> {
        self.colunas
            .iter()
            .filter(|(_, c)| c.marcada)
            .map(|(n, _)| n.clone())
            .collect()
    }

    /// Marca ou desmarca uma coluna (em todos os arquivos, D37).
    pub fn marcar(&mut self, nome: &str, marcada: bool, cx: &mut Context<Self>) {
        if let Some(c) = self.colunas.get_mut(nome) {
            c.marcada = marcada;
        }
        self.sincronizar_tabelas(cx);
        self.config_mudou(cx);
    }

    /// Leva as marcações às caixas do cabeçalho das tabelas da Prévia.
    fn sincronizar_tabelas(&self, cx: &mut Context<Self>) {
        let marcadas = self.marcadas();
        for a in &self.arquivos {
            a.tabela.update(cx, |t, cx| {
                t.delegate_mut().marcadas = marcadas.clone();
                cx.notify();
            });
        }
    }

    pub fn trocar_tecnica(
        &mut self,
        nome: &str,
        tecnica: pii_veil_nucleo::NomeTecnica,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(c) = self.colunas.get(nome) else {
            return;
        };
        if c.painel.tecnica() == tecnica {
            return;
        }
        let painel = Painel::novo(tecnica, &c.contexto(nome), window, cx);
        if let Some(c) = self.colunas.get_mut(nome) {
            c.painel = painel;
        }
        self.config_mudou(cx);
    }

    // ------------------------------------------------------------ receita

    /// A receita da configuração atual: colunas marcadas, na ordem dos arquivos. A seção
    /// `[cifra]` é a da receita carregada, se houver: com a mesma senha, a execução
    /// reaproveita o sal e chega à mesma chave (D13), como na linha de comando.
    pub fn receita(&self, cx: &App) -> Receita {
        let colunas = self
            .nomes_em_ordem()
            .into_iter()
            .filter_map(|n| {
                let c = self.colunas.get(&n).filter(|c| c.marcada)?;
                Some(c.painel.config(&c.contexto(&n), cx))
            })
            .collect();
        Receita {
            versao: VERSAO_RECEITA,
            idioma: Some(idioma(cx)),
            cifra: self
                .receita_carregada
                .as_ref()
                .and_then(|r| r.cifra.clone()),
            colunas,
        }
    }

    /// A receita para "Salvar receita como…": depois de executar, com a seção `[cifra]`
    /// que a execução usou (a mesma da receita gravada ao lado da saída), para que a
    /// receita salva também sirva para reverter.
    fn receita_para_salvar(&self, cx: &App) -> Receita {
        let receita = self.receita(cx);
        match &self.relatorio {
            Some(rel) => Receita {
                cifra: rel.cifra.clone(),
                ..receita
            },
            None => receita,
        }
    }

    pub fn carregar_receita(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(caminhos))) = rx.await
                && let Some(caminho) = caminhos.into_iter().next()
            {
                let _ = this.update_in(cx, |j, window, cx| j.aplicar_receita(&caminho, window, cx));
            }
        })
        .detach();
    }

    /// Aplica uma receita: ela passa a definir quais colunas são tratadas e como.
    fn aplicar_receita(&mut self, caminho: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let receita = match Receita::carregar(caminho) {
            Ok(r) => r,
            Err(e) => {
                let msg = erros::mensagem(cx, &e);
                window.push_notification(Notification::error(msg), cx);
                return;
            }
        };
        for c in self.colunas.values_mut() {
            c.marcada = false;
        }
        let mut aplicadas = 0;
        let mut ausentes = Vec::new();
        for cfg in &receita.colunas {
            let Some(c) = self.colunas.get(&cfg.nome) else {
                ausentes.push(format!("“{}”", cfg.nome));
                continue;
            };
            let painel = Painel::de_receita(cfg, &c.contexto(&cfg.nome), window, cx);
            if let Some(c) = self.colunas.get_mut(&cfg.nome) {
                c.painel = painel;
                c.marcada = true;
                aplicadas += 1;
            }
        }
        let msg = tf(cx, "receita_carregada", &[("n", &aplicadas.to_string())]);
        window.push_notification(Notification::success(msg), cx);
        if !ausentes.is_empty() {
            let msg = tf(cx, "receita_ausentes", &[("colunas", &ausentes.join(", "))]);
            window.push_notification(Notification::warning(msg), cx);
        }
        // O modo da chave segue a receita: senha, se ela foi cifrada com senha.
        let senha = receita
            .cifra
            .as_ref()
            .is_some_and(|c| c.modo == ModoChave::Senha);
        self.escolha_chave.escolher(senha, window, cx);
        self.receita_carregada = Some(receita);
        self.sincronizar_tabelas(cx);
        self.config_mudou(cx);
    }

    pub fn salvar_receita(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receita = self.receita_para_salvar(cx);
        let pasta = self
            .pasta_destino(cx)
            .or_else(|| {
                self.arquivos
                    .first()
                    .and_then(|a| a.inspecao.caminho.parent().map(Path::to_path_buf))
            })
            .unwrap_or_default();
        let rx = cx.prompt_for_new_path(&pasta, Some("receita.toml"));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(caminho))) = rx.await {
                let resultado = std::fs::write(&caminho, receita.para_toml());
                let _ = this.update_in(cx, |_, window, cx| {
                    let nota = match resultado {
                        Ok(()) => Notification::success(tf(
                            cx,
                            "receita_salva",
                            &[("caminho", &caminho.display().to_string())],
                        )),
                        Err(e) => Notification::error(erros::mensagem(
                            cx,
                            &Erro::Io {
                                caminho: caminho.clone(),
                                fonte: e,
                            },
                        )),
                    };
                    window.push_notification(nota, cx);
                });
            }
        })
        .detach();
    }

    // ------------------------------------------------------------ executar

    pub fn pasta_destino(&self, cx: &App) -> Option<PathBuf> {
        let v = self.pasta.read(cx).value().trim().to_string();
        (!v.is_empty()).then(|| PathBuf::from(v))
    }

    pub fn procurar_pasta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(caminhos))) = rx.await
                && let Some(pasta) = caminhos.into_iter().next()
            {
                let _ = this.update_in(cx, |j, window, cx| {
                    j.pasta.update(cx, |s, cx| {
                        s.set_value(pasta.display().to_string(), window, cx)
                    });
                    j.config_mudou(cx);
                });
            }
        })
        .detach();
    }

    /// Nome de saída padrão, com o sufixo do idioma (D24): `pacientes_tratado.csv`.
    pub fn nome_padrao(cx: &App, entrada: &Path) -> String {
        nome_com_sufixo(entrada, &[], &t(cx, "sufixo"))
    }

    fn atualizar_placeholders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pasta = t(cx, "pasta_padrao");
        self.pasta
            .update(cx, |s, cx| s.set_placeholder(pasta, window, cx));
        for a in &self.arquivos {
            let padrao = Self::nome_padrao(cx, &a.inspecao.caminho);
            a.saida
                .update(cx, |s, cx| s.set_placeholder(padrao, window, cx));
        }
    }

    pub fn executar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.execucao.is_some() {
            return;
        }
        self.erro = None;
        let receita = self.receita(cx);
        let segredo = if self.usa_cifra_reversivel() {
            match self.escolha_chave.segredo(cx) {
                Ok(s) => s,
                Err(chave) => {
                    self.erro = Some(t(cx, chave));
                    cx.notify();
                    return;
                }
            }
        } else {
            Segredo::GerarChave
        };
        let entradas: Vec<ArquivoEntrada> = self
            .arquivos
            .iter()
            .map(|a| {
                let digitado = a.saida.read(cx).value().trim().to_string();
                let nome = if digitado.is_empty() {
                    Self::nome_padrao(cx, &a.inspecao.caminho)
                } else {
                    digitado
                };
                ArquivoEntrada::new(&a.inspecao.caminho).com_saida(nome)
            })
            .collect();
        let (pasta_saida, idioma) = (self.pasta_destino(cx), idioma(cx));
        // O segredo vai para a thread da execução e é solto (e apagado) lá.
        self.em_segundo_plano(
            move |progresso| {
                let opcoes = Opcoes {
                    pasta_saida,
                    progresso: Some(progresso),
                    idioma,
                    segredo,
                    ..Opcoes::default()
                };
                pii_veil_nucleo::executar(&receita, &entradas, &opcoes)
            },
            Self::fim_execucao,
            window,
            cx,
        );
    }

    /// Roda uma operação do núcleo (executar ou reverter) em segundo plano, com a barra
    /// de progresso, e entrega o resultado a `fim` de volta na interface.
    pub fn em_segundo_plano(
        &mut self,
        operacao: impl FnOnce(Progresso) -> Result<Relatorio, Erro> + Send + 'static,
        fim: fn(&mut Self, Result<Relatorio, Erro>, &mut Window, &mut Context<Self>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (execucao, progresso) = Execucao::iniciar(cx);
        let tarefa = cx.background_spawn(async move { operacao(progresso) });
        cx.spawn_in(window, async move |this, cx| {
            let resultado = tarefa.await;
            let _ = this.update_in(cx, |j, window, cx| fim(j, resultado, window, cx));
        })
        .detach();
        self.execucao = Some(execucao);
        cx.notify();
    }

    fn fim_execucao(
        &mut self,
        resultado: Result<Relatorio, Erro>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.execucao = None;
        match resultado {
            Ok(mut relatorio) => {
                // A chave gerada sai do relatório: é exibida uma vez e solta (D17).
                if let Some(chave) = relatorio.chave_gerada.take() {
                    self.mostrar_chave(chave);
                }
                // A senha foi usada: sai dos campos.
                self.escolha_chave.apagar(window, cx);
                self.relatorio = Some(relatorio);
                self.passo = 4;
                self.rolar_ao_topo();
            }
            Err(e) => self.erro = Some(erros::mensagem(cx, &e)),
        }
        cx.notify();
    }

    pub fn progresso(&self) -> Option<f32> {
        self.execucao
            .as_ref()
            .map(|e| f32::from_bits(e.progresso.load(Ordering::Relaxed)))
    }

    /// Volta à configuração para ajustar e executar de novo.
    pub fn ajustar_de_novo(&mut self, cx: &mut Context<Self>) {
        self.relatorio = None;
        self.passo = 2;
        cx.notify();
    }

    // ------------------------------------------------------------ preferências

    pub fn trocar_tema(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let escuro = !cx.theme().is_dark();
        self.preferencias.tema = Some(if escuro { Tema::Escuro } else { Tema::Claro });
        self.preferencias.salvar();
        paleta::aplicar(escuro, window, cx);
        cx.notify();
    }

    pub fn trocar_idioma(&mut self, novo: Idioma, window: &mut Window, cx: &mut Context<Self>) {
        self.preferencias.idioma = Some(novo);
        self.preferencias.salvar();
        definir_idioma(novo, cx);
        self.atualizar_placeholders(window, cx);
        self.escolha_chave.atualizar_textos(window, cx);
        self.reversao.atualizar_textos(window, cx);
        // Só os textos da tela mudam: um resultado já gravado continua válido, e só as
        // próximas receitas e relatórios saem no novo idioma (D30).
        cx.notify();
    }
}

/// `<radical><_sufixo>.<extensão>` a partir de um arquivo, tirando antes do radical o
/// primeiro dos `tirar` que o termine: `pacientes_tratado.csv` → `pacientes_restaurado.csv`.
pub fn nome_com_sufixo(entrada: &Path, tirar: &[String], sufixo: &str) -> String {
    let radical = entrada.file_stem().unwrap_or_default().to_string_lossy();
    let radical = tirar
        .iter()
        .find_map(|t| radical.strip_suffix(t.as_str()))
        .unwrap_or(&radical);
    match entrada.extension() {
        Some(ext) => format!("{radical}_{sufixo}.{}", ext.to_string_lossy()),
        None => format!("{radical}_{sufixo}"),
    }
}

fn mesmo_arquivo(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Define o idioma da interface e dos textos internos dos componentes.
pub fn definir_idioma(idioma: Idioma, cx: &mut App) {
    cx.set_global(Lingua(idioma));
    gpui_kit::component::set_locale(match idioma {
        Idioma::Pt => "pt-BR",
        Idioma::En => "en",
    });
}

// ---------------------------------------------------------------- moldura

impl Render for Janela {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = paleta(cx);
        self.passo = self.passo.min(self.passo_maximo());
        let conteudo = match self.modo {
            Modo::Reverter => self.render_reverter(cx).into_any_element(),
            Modo::Tratar => v_flex()
                .gap(px(10.))
                .child(self.render_etapas(cx))
                .child(match self.passo {
                    0 => self.render_abrir(window, cx).into_any_element(),
                    1 => self.render_previa(window, cx).into_any_element(),
                    2 => self.render_configurar(cx).into_any_element(),
                    3 => self.render_executar(window, cx).into_any_element(),
                    _ => self.render_relatorio(cx).into_any_element(),
                })
                .child(self.render_navegacao(cx))
                .into_any_element(),
        };
        let chave = self.render_chave(cx);
        // A Prévia ocupa a largura da janela; as demais telas mantêm largura de leitura.
        let largura_total = self.modo == Modo::Tratar && self.passo == 1;
        v_flex()
            .relative()
            .size_full()
            .bg(p.fundo)
            .text_color(p.texto)
            .text_size(px(14.))
            .child(self.render_topo(cx))
            .child(
                div()
                    .id("rolagem")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.rolagem)
                    .child(
                        h_flex().w_full().justify_center().child(
                            div()
                                .w_full()
                                .when(!largura_total, |d| d.max_w(px(980.)))
                                .px(px(24.))
                                .py(px(10.))
                                .pb(px(24.))
                                .child(conteudo),
                        ),
                    ),
            )
            .children(chave)
    }
}

impl Janela {
    fn render_topo(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = paleta(cx);
        let segmento = |id: &'static str, rotulo: SharedString, ativo: bool, modo: Modo| {
            div()
                .id(id)
                .px(px(12.))
                .py(px(4.))
                .cursor_pointer()
                .when(ativo, |d| {
                    d.bg(p.destaque)
                        .text_color(p.sobre_destaque)
                        .font_weight(FontWeight::BOLD)
                })
                .child(rotulo)
                .on_click(cx.listener(move |j, _, _, cx| {
                    if j.execucao.is_none() {
                        j.modo = modo;
                        cx.notify();
                    }
                }))
        };
        let atual = idioma(cx);
        let janela = cx.entity().downgrade();
        let opcao_idioma = |i: Idioma, rotulo: &'static str| {
            let janela = janela.clone();
            Opcao {
                rotulo: rotulo.into(),
                marcada: atual == i,
                desabilitada: false,
                ao_escolher: std::rc::Rc::new(move |window, cx| {
                    let _ = janela.update(cx, |j, cx| j.trocar_idioma(i, window, cx));
                }),
            }
        };
        let escuro = cx.theme().is_dark();
        h_flex()
            .w_full()
            .gap(px(14.))
            .px(px(24.))
            .py(px(12.))
            .bg(p.superficie)
            .border_b_1()
            .border_color(p.borda)
            .child(
                h_flex()
                    .text_size(px(17.))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .child("pii")
                    .child(div().text_color(p.destaque).child("·"))
                    .child("veil"),
            )
            .child(
                h_flex()
                    .border_1()
                    .border_color(p.borda)
                    .rounded(px(8.))
                    .overflow_hidden()
                    .child(segmento(
                        "modo-tratar",
                        t(cx, "modo_tratar"),
                        self.modo == Modo::Tratar,
                        Modo::Tratar,
                    ))
                    .child(segmento(
                        "modo-reverter",
                        t(cx, "modo_reverter"),
                        self.modo == Modo::Reverter,
                        Modo::Reverter,
                    )),
            )
            .child(div().flex_1())
            .child(div().id("idioma").child(ui::escolha(
                "seletor-idioma",
                match atual {
                    Idioma::Pt => "PT".into(),
                    Idioma::En => "EN".into(),
                },
                vec![
                    opcao_idioma(Idioma::Pt, "PT"),
                    opcao_idioma(Idioma::En, "EN"),
                ],
            )))
            .child(
                Button::new("tema")
                    .ghost()
                    .small()
                    .icon(if escuro {
                        IconName::Sun
                    } else {
                        IconName::Moon
                    })
                    .label(t(cx, if escuro { "modo_claro" } else { "modo_noturno" }))
                    .tooltip(t(cx, "tema"))
                    .on_click(cx.listener(|j, _, window, cx| j.trocar_tema(window, cx))),
            )
    }

    fn render_etapas(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = paleta(cx);
        let maximo = self.passo_maximo();
        h_flex()
            .flex_wrap()
            .gap(px(6.))
            .py(px(4.))
            .children(PASSOS.iter().enumerate().map(|(i, chave)| {
                let atual = i == self.passo;
                let feito = i < self.passo;
                let bloqueado = i > maximo;
                let circulo = div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(24.))
                    .rounded_full()
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .map(|d| {
                        if atual {
                            d.bg(p.destaque)
                                .text_color(p.sobre_destaque)
                                .child((i + 1).to_string())
                        } else if feito {
                            d.bg(p.ok_fundo)
                                .text_color(p.ok)
                                .child(Icon::new(IconName::Check).xsmall())
                        } else {
                            d.bg(p.superficie2).child((i + 1).to_string())
                        }
                    });
                h_flex()
                    .id(("passo", i))
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(20.))
                    .border_1()
                    .border_color(if atual { p.borda } else { transparent_black() })
                    .when(atual, |d| d.bg(p.superficie).font_weight(FontWeight::BOLD))
                    .when(!atual, |d| d.text_color(p.apagado))
                    .when(bloqueado, |d| d.opacity(0.45))
                    .when(!bloqueado, |d| d.cursor_pointer())
                    .child(circulo)
                    .child(t(cx, chave))
                    .on_click(cx.listener(move |j, _, _, cx| {
                        if j.execucao.is_none() {
                            j.ir_para(i, cx)
                        }
                    }))
            }))
    }

    fn render_navegacao(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let maximo = self.passo_maximo();
        let passo = self.passo;
        let voltar = Button::new("voltar")
            .ghost()
            .label(t(cx, "voltar"))
            .disabled(passo == 0)
            .on_click(cx.listener(move |j, _, _, cx| j.ir_para(passo.saturating_sub(1), cx)));
        match passo {
            0..=2 => h_flex().mt(px(14.)).justify_between().child(voltar).child(
                Button::new("avancar")
                    .primary()
                    .label(t(cx, "avancar"))
                    .disabled(passo + 1 > maximo)
                    .on_click(cx.listener(move |j, _, _, cx| j.ir_para(passo + 1, cx))),
            ),
            3 if self.execucao.is_none() => h_flex().mt(px(14.)).child(voltar),
            _ => h_flex(),
        }
    }
}
