# Decisões de projeto

Registro das decisões tomadas a partir de `proposta.md`. Cada decisão tem um código (D#) para referência.

## 1. Contexto

- **D1 — Uso e plataforma:** uso individual, local. Deve rodar em Windows 11 **e** Windows 10 (outro ambiente). Nenhum dado sai da máquina. Empacotamento/containerização será tratado em outro momento.
- **D2 — Volume:** variável. Arquivos de até ~2 GB já ocorreram, embora sejam raros.
- **D11 — Memória:** carregar o arquivo inteiro na memória é aceitável. Máquinas de 8 GB existem, mas não serão usadas para arquivos de ~2 GB.

## 2. Princípio de integridade

- **D3 — Preservar vícios:** fora das colunas tratadas, nada muda. Nas colunas tratadas, o valor novo preserva o tipo do dado, o comprimento, a classe de cada caractere (dígito → dígito, letra → letra, mesma caixa), pontuação e espaços nas mesmas posições, nulos e vazios, e os erros de digitação/estrutura (ex.: CPF com 10 dígitos continua com 10). O app **não** limpa nem corrige dados.

## 3. Catálogo de técnicas

- **D4 — Cifragem reversível** (une "mascaramento estático com recuperação" e "encriptação com chave"): troca o valor por outro de mesmo formato. A chave existe só no ato da cifragem — nunca é gravada em lugar algum. A decifragem é feita pelo próprio app, e o usuário precisa ter guardado a chave.
- **D5 — Cifragem irreversível** ("encriptação sem chave"): mesmo formato, chave aleatória descartada ao final. Não há recuperação possível.
- **D6 — Substituição por lógicas:** troca por valor fictício e plausível, gerado por regras (matrizes de nome/sobrenome, CPF, regras customizadas). Irreversível.
- **D7 — Embaralhamento entre linhas** ("scrambler"): os valores da coluna são permutados entre as linhas. Preserva a distribuição e as estatísticas da coluna (média etc.), mas quebra o vínculo com o resto da linha.
- **D8 — Redação** ("redacting"): em texto, caracteres trocados por um símbolo fixo, mantendo o comprimento. Em colunas numéricas ou de data, o usuário escolhe entre um valor fixo e nulo.
- **D9 — Injeção de ruído:** para colunas numéricas e de data, soma um desvio aleatório. Intensidade configurada por coluna.
- **D10 — Temperar:** ruído direcionado — dar um peso ou desvio padrão diferente aos dados como são apresentados. A redução de precisão (ex.: idade → faixa, data → mês/ano) é uma forma de temperar.
- **D12 — Excel (xlsx):** o arquivo é reescrito. Valores, tipos, abas e formatos de número/data são mantidos; cores, fórmulas (gravadas como valor calculado), gráficos e formatação condicional se perdem. A interface **avisa antes** (tooltip/aviso) o que será perdido, para o usuário decidir se segue ou converte o arquivo por conta própria antes. O relatório final também registra as perdas.

### 3a. Consistência

- **D13 — Consistência opcional:** interruptor "Consistente" por coluna. Ligado por padrão em D5 (cifragem irreversível) e D6 (substituição), valendo dentro da execução; desligado, cada ocorrência recebe substituto independente. Em D4 (cifragem reversível) é inerente e não pode ser desligado. Tooltip explica a troca (preserva contagens/joins × expõe frequências).
- **D22 — Vários arquivos por execução:** uma execução pode tratar vários arquivos, com a mesma chave e consistência entre eles.
- **D37 — Colunas ligadas entre arquivos:** colunas com a mesma técnica e o mesmo tipo de substituto (ex.: `cpf` em um arquivo e `cpf_paciente` em outro) compartilham a consistência automaticamente — o mesmo valor vira o mesmo substituto. A etapa Configurar mostra "ligada a: `arquivo › coluna`", com opção de desligar a ligação. Na cifragem, a sub-chave é derivada por **grupo de colunas ligadas**, não por coluna individual (refina D18).

### 3b. Geradores fictícios

- **D14 — Nomes:** o substituto preserva o número de partes (incluindo partículas como "da", "de"), a caixa, a presença ou ausência de acentos e o gênero do primeiro nome. Matrizes de primeiros nomes (com gênero) e sobrenomes brasileiros comuns, a partir de fontes públicas (ex.: IBGE). O **número de letras não precisa ser preservado** ("ana" pode virar "bia" ou "amanda"): para nomes, a regra de comprimento de D3 não se aplica.
- **D15 — CPF/CNPJ:** dígitos verificadores forçados a ficar **errados** — nunca gera um documento válido nem acerta um real. Pontuação, comprimento e vícios do original preservados (D3).

### 3c. Regras customizáveis

- **D16 — Linguagem de máscara por coluna:** `#` dígito, `A` maiúscula, `a` minúscula, `*` alfanumérico, `[ABC]`/`[A-F]` conjunto, demais caracteres literais (ex.: matrícula `#######A`). O app sugere a máscara a partir de uma amostra; o usuário ajusta. Valores fora da máscara são tratados caractere a caractere. A sintaxe fica disponível num **tooltip** na interface. Regex completo fica para depois.

### 3d. Chaves

- **D17 — Origem da chave:** duas opções. (a) Padrão: o app gera uma chave aleatória longa e a mostra uma única vez. (b) Opcional: o usuário digita uma senha e a chave é derivada com Argon2id, com aviso exigindo senha longa.
- **D18 — Escopo da chave:** uma única chave por execução; sub-chaves derivadas internamente por coluna — ou por grupo de colunas ligadas entre arquivos (D37).
- **D19 — Campos curtos:** a cifragem reversível (FF1) é bloqueada em colunas com menos de **1 milhão de valores possíveis** (domínio mínimo exigido pelo rascunho NIST SP 800-38G Rev.1), com explicação na interface e sugestão de outra técnica. A coluna inteira só é bloqueada se a maioria dos valores estiver abaixo do limite.
- **D35 — Valores curtos em coluna cifrável:** quando a coluna passa no limite mas alguns valores são curtos demais (ex.: "Ana" = 26³ ≈ 17 mil possibilidades), o usuário escolhe por coluna, com tooltip explicativo: **(padrão) cifrar mesmo assim**, com o relatório contando quantos ficaram fracos; ou **redigir os curtos**, que então não poderão ser revertidos, com o relatório contando quantos.

### Ruído e temperar

- **D20 — Parâmetros do ruído:** intensidade em percentual, valor absoluto ou desvio padrão (normal). Resultado arredondado ao tipo original; limites mínimo/máximo opcionais.
- **D21 — Formas de temperar:** (1) reduzir precisão — arredondar, agrupar em faixas, truncar datas; (2) reescalar a dispersão em torno da média (muda o desvio padrão, mantém a média); (3) aplicar um peso (fator multiplicativo). Sem condicionamento por grupos na v1.

## 4. Interface

- **D23 — Fluxo:** (1) Abrir arquivos, com avisos de xlsx; (2) Prévia com colunas suspeitas de PII pré-marcadas — decisão sempre do usuário; (3) Configurar técnica/parâmetros/máscara/consistência por coluna; (4) Executar, com exibição única da chave; (5) Relatório. Modo separado **Reverter** para decifrar com a chave.
- **D24 — Saídas:** o original nunca é sobrescrito. O usuário escolhe a pasta de destino e **o nome do arquivo de saída**; sem nome, usa-se o sufixo padrão (ex.: `pacientes_tratado.csv`). Também grava uma **receita** (colunas, técnicas, parâmetros, sal — nunca chave nem dados originais), necessária ao modo Reverter, e um **relatório**.
- **D25 — Idiomas:** português e inglês. Textos em arquivos separados.
- **D26 — Tema escuro:** a interface tem modo noturno ("Night Mode").
- **D29 — Tema na prática:** na primeira abertura segue o tema do Windows; botão para trocar manualmente; escolha salva.
- **D30 — Idioma inicial:** idioma do Windows (português ou inglês; outros → inglês), com seletor nas configurações. Receita e relatório saem no idioma escolhido.
- **D36 — Layout escolhido: assistente passo a passo** (variante A do protótipo, branch `prototype/interface`). Etapas numeradas Abrir → Prévia → Configurar → Executar → Relatório, com Voltar/Avançar e etapas futuras bloqueadas até as anteriores estarem completas; Configurar lista as colunas tratadas em blocos expansíveis, cada um com técnica, parâmetros e "antes → depois"; Reverter é um modo separado, alternado no topo. **Aprovado como está** (fecha a issue #2).
- **D27 — Protótipo:** protótipo HTML clicável das 5 telas + modo Reverter, com dados fictícios, aprovado antes do desenvolvimento e depois traduzido para GPUI.

## 5. Infraestrutura

- **D28 — Arquitetura em três partes:** núcleo (biblioteca Rust com todas as técnicas, sem interface), linha de comando (executa a partir de uma receita; serve para container/automação) e app GPUI sobre o mesmo núcleo.
- **D31 — GPUI mantido:** a preocupação com GPU é pequena (Windows 10/11 têm DirectX 11 em software). Um teste rápido no Windows 10 na fase 0 basta; plano B só se falhar.
- **D32 — Proteção contra vazamento:** (1) `.gitignore` bloqueia todos os arquivos de dados e o `proposta.md`; só exemplos fictícios em `exemplos/`; (2) o app nunca registra valores de dados em logs, erros ou relatórios — só nomes de colunas e contagens; (3) a chave nunca aparece em logs nem permanece na área de transferência além do necessário.
- **D33 — Testes da regra de ouro (D3):** testes baseados em propriedades geram milhares de valores com vícios e verificam tipo, comprimento, classe de caractere e pontuação preservados, por técnica. Teste de ida e volta (abrir e salvar sem tratar = idêntico) por formato.

## 6. Plano

- **D34 — Fases:** ver `docs/plano.md`.

- **D38 — CSV/TSV preservando bytes:** CSV e TSV não passam pelo `polars` (que reserializa o arquivo e quebraria D3). Um leitor próprio guarda a posição de cada campo; a saída copia o original e troca só os campos tratados — aspas, fins de linha, BOM, linhas irregulares e colunas não tratadas ficam idênticos. `polars` continua previsto para Parquet.
- **D39 — Formatos de receita e relatório:** receita em **TOML**; relatório em **Markdown** (`<saída>.relatorio.md`).
- **D40 — Delimitador e codificação automáticos:** o delimitador (`,` `;` tab `|`) é detectado na primeira linha (o cabeçalho); se ela não tem nenhum, o arquivo é lido como **uma coluna só**, sem delimitador — valores como `4520,50` não são divididos (#21); arquivos que não são UTF-8 válido são tratados como **Windows-1252** (padrão do Excel em português) e gravados na mesma codificação.

- **D41 — Toolchain e executável portátil:** Rust fixado em 1.100.1 por projeto (`rust-toolchain.toml`; o GPUI usa APIs estabilizadas nessa versão). Executáveis Windows embutem o runtime do C (`crt-static`), para rodar sem instalar o Visual C++ Redistributable.

- **D42 — Fonte das matrizes de nomes:** listas de primeiros nomes (por gênero) e sobrenomes compiladas manualmente com nomes frequentes no Brasil, tendo como referência o ranking público do Censo 2010 do IBGE. Nenhum conjunto de dados de terceiros foi copiado (resolve o ponto em aberto de D14).
- **D43 — Consistência por tabela em memória:** a substituição consistente usa, por grupo de colunas ligadas, uma tabela original → substituto que só existe durante a execução. Ela garante que originais distintos recebam substitutos distintos sempre que o espaço permite; quando não permite (ex.: nomes de uma palavra), a colisão é contada no relatório. A chave ignora caixa, acentos e espaços (nomes) e pontuação (CPF/CNPJ). Na receita: `substituto`, `consistente` (padrão: sim) e `grupo` (D37: mesmo substituto + mesmo grupo = colunas ligadas).
- **D44 — CNPJ alfanumérico:** a validação e a geração de CNPJ aceitam o formato alfanumérico da Receita Federal (letras nas 12 primeiras posições; valor do caractere = ASCII − 48). Substitutos têm sempre dígitos verificadores errados (D15).

- **D45 — Máscaras na prática:** na receita, `substituto = "mascara"` + `mascara = "#######A"`. Sem `grupo`, colunas ficam ligadas só se usarem **a mesma máscara** (matrícula e prontuário não se misturam). Inspecionar sugere máscara apenas em colunas de texto com cara de identificador: ≥ 90% dos valores com o mesmo comprimento, valores majoritariamente distintos e ao menos duas posições variáveis.

- **D46 — Construção da cifragem:** cada posição do valor tem uma classe (dígito, maiúscula, minúscula, maiúscula ou minúscula acentuada; o resto é literal) e o valor vira um único número em base mista, cifrado com **FF1** (crate `fpe`, que já impõe o domínio mínimo de 1 milhão do rascunho NIST) em base 2 com *cycle-walking*. O *tweak* inclui o grupo e o padrão de classes. Em colunas inteiras, o primeiro dígito não vira zero. Valores curtos com política "cifrar" (D35) usam uma permutação com chave do domínio (Fisher–Yates com fluxo SHA-256, estável entre versões) — reversível, mas fraca. Chave mestra de 256 bits; sub-chave por grupo via HMAC-SHA256 (D18/D37); senha via Argon2id (64 MiB, 3 passadas). A receita gravada pelo Executar (`<saída>.receita.toml`) leva só a seção `[cifra]` (modo, verificador, sal, parâmetros) — nunca a chave. Limitação conhecida: a expansão interna da chave AES dentro de `fpe`/`aes` não é apagada da memória por essas crates; nossas cópias são (`zeroize`).
- **D47 — Segredos na linha de comando:** chave e senha são lidas sem eco no terminal ou, para automação, de `PII_VEIL_CHAVE` / `PII_VEIL_SENHA`; nunca por argumento. A chave gerada é exibida uma única vez, no stderr. `reverter` descobre pela receita se deve pedir chave ou senha.

- **D48 — Camada de arquivos e formatos:** todo formato é lido como arquivo → abas → colunas de texto, e cada formato regrava a si mesmo. **Arquivo sem nenhuma mudança é copiado byte a byte** (em qualquer formato — um .xlsx sem colunas tratadas não perde nada). **Parquet:** tipos nativos preservados (texto ↔ tipo via Arrow); só colunas escalares podem ser tratadas (compostas → erro claro); compressão da origem reaproveitada. **XLSX:** todas as abas; valores, tipos de célula e formatos de número/data de cada célula preservados; fórmulas gravadas como valor calculado; o inventário de perdas (fórmulas, cores/fontes/bordas, gráficos, imagens, comentários, tabelas, tabelas dinâmicas, formatação condicional, validação, células mescladas, hiperlinks, nomes definidos, larguras/alturas/painéis) é detectado no próprio arquivo e aparece em Inspecionar e no relatório; datas são lidas pelo calendário e gravadas no sistema 1900 (pastas no sistema 1904 ficam corretas).

- **D49 — Formato pelo conteúdo e planilhas antigas:** o formato é identificado pela assinatura dos bytes, não pela extensão — um `.xls` que na verdade é CSV/TSV (comum em exportações de sistemas) é tratado como texto e gravado de volta idêntico, com a mesma extensão. Planilhas `.xls`, `.xlsm`, `.xlsb` e `.ods` são lidas e **gravadas como `.xlsx`** (não há biblioteca Rust para gravar esses formatos), sempre — mesmo sem colunas tratadas —, com aviso antes de tratar e no relatório (inclui "macros (VBA)" no `.xlsm`). Datas ISO do `.ods` viram datas; durações mantêm formato de duração. Páginas HTML/XML com extensão de planilha são recusadas com orientação para salvar como `.xlsx` ou `.csv`.

- **D50 — Configuração por nome de coluna na interface:** como a receita (D37), a interface configura **por nome de coluna**, valendo em todos os arquivos abertos. Marcar ou desmarcar uma coluna na Prévia vale para a coluna de mesmo nome em todos os arquivos; em Configurar, cada coluna aparece uma vez, sob o primeiro arquivo em que ocorre, com a nota "mesma configuração também em: …". Carregar uma receita substitui as marcações: passam a ser tratadas exatamente as colunas da receita (as ausentes nos arquivos abertos são avisadas). Técnicas que a versão ainda não edita entram com os parâmetros da receita, usados como estão.
- **D51 — Idioma da receita e do relatório (refina D30):** o relatório Markdown sai inteiro no idioma escolhido (inclusive tipos, técnicas e perdas do .xlsx). A receita ganha o campo `idioma` e um cabeçalho comentado no idioma; **chaves e valores do TOML continuam identificadores fixos** (em português), para que uma receita gravada em um idioma funcione em qualquer outro. O nome de saída padrão da interface usa o sufixo do idioma (`_tratado` / `_treated`); a linha de comando mantém `_tratado`.
- **D52 — Preferências da interface:** tema e idioma escolhidos à mão ficam em `%APPDATA%\pii-veil\preferencias.toml`. Sem escolha gravada, o app segue o Windows: tema claro/escuro do sistema (acompanhando mudanças durante o uso) e **idioma de exibição** do Windows (português → português; qualquer outro → inglês). A interface também abre arquivos passados na linha de comando ("Abrir com").
- **D53 — Técnicas na interface: compatibilidade, sugestões e ligação:** a etapa Configurar só oferece as técnicas que o núcleo aceita no tipo da coluna: redação e embaralhamento em todos; ruído e temperar em números e datas; substituição (e as cifragens) em texto e inteiro. Isso difere do protótipo, que só oferecia substituição em texto: em inteiro ela aceita CPF, CNPJ e máscara (nome só em texto). Ao marcar uma coluna, a técnica sugerida segue o motivo da suspeita: nome, CPF ou CNPJ → substituição; identificador com máscara sugerida → substituição por máscara; datas → temperar (truncar ao mês); demais números → ruído (±5%); texto → redação. A máscara começa com a sugestão de Inspecionar (D45) e, em colunas inteiras, com um `#` por dígito do primeiro valor. A ligação entre colunas (D37) aparece como "Ligar às colunas com o mesmo substituto" e lista as colunas ligadas; desmarcar grava `grupo = <nome da coluna>`. Campos numéricos aceitam vírgula decimal. Um texto que não é número é recusado com erro, nunca ignorado: o núcleo passou a recusar também limites de ruído que não são números.
- **D54 — Chave na área de transferência (refina D32):** o botão "Copiar" da chave gerada grava pela API do Windows, marcando o conteúdo como **fora do histórico (Win+V), da sincronização na nuvem e de monitores** da área de transferência — a cópia comum do GPUI não marca, e a chave ficaria guardada no histórico. Depois de **30 s**, ou ao fechar o app, a área de transferência é esvaziada **só se nada foi copiado depois** (número de sequência da área de transferência inalterado).
- **D55 — Segredos na interface (espelha D47):** a chave gerada aparece **uma única vez**, numa janela sobre o relatório, e é solta da memória ao clicar "Guardei a chave". A senha é digitada **duas vezes** (como na linha de comando: um erro de digitação tornaria a reversão impossível), com aviso enquanto tiver menos de 16 caracteres; não é aparada. Chave e senha são lidas do campo direto para memória apagada ao sair de escopo (`zeroize`) e os campos são esvaziados após um tratamento ou reversão bem-sucedidos; nada vai para log, preferências ou disco. Limitação conhecida (como em D46): o texto interno do campo de digitação do GPUI e o texto da chave exibida não podem ser apagados por nós.
- **D56 — Cifragem e Reverter na interface:** Inspecionar passou a contar os **valores curtos** de cada coluna (D35); a política "cifrar mesmo assim / redigir" só aparece quando há curtos e a coluna não está bloqueada. Bloqueio (D19) e curtos são somados em todos os arquivos com a coluna (D50); a cifragem reversível bloqueada aparece desabilitada na lista, "— bloqueada", com aviso e explicação. As duas cifragens usam a ligação entre colunas de D37/D53 (sem `grupo`, todas as colunas da mesma cifragem ficam ligadas, como no núcleo); a reversível não tem o interruptor "Consistente". No modo Reverter, a receita é procurada sozinha ao lado do arquivo tratado (`<arquivo>.receita.toml`); a tabela da receita marca cada coluna como recuperável ou não (e avisa que valores curtos redigidos não voltam); o campo pede chave ou senha conforme a receita; a saída troca o sufixo do tratamento (`_tratado`/`_treated`) pelo do idioma (`_restaurado`/`_restored`), numa pasta de destino opcional.
- **D57 — Distribuição Windows: pacote portátil (refina D1/D41):** a distribuição é um **.zip portátil**, sem instalador: `pii-veil-<versão>-windows-x64.zip` com `pii-veil-app.exe` (interface, sem janela de console), `pii-veil.exe` (linha de comando), `LEIA-ME.txt` (português e inglês, UTF-8 com BOM para o Bloco de Notas do Windows 10) e `exemplos\` (receitas e CSVs fictícios). O usuário extrai e executa; a única coisa gravada fora da pasta são as preferências (D52). Gerado por `empacotamento\empacotar.ps1` (`cargo build --release --locked` + cópia + zip em `target\pacote\`, fora do git). Perfil `release` com LTO completo, `codegen-units = 1` e símbolos removidos; o `.pdb` não vai no pacote. Os dois `.exe` embutem ícone (`empacotamento\pii-veil.ico`, id 1, também usado pelo GPUI na janela) e informações de versão do `Cargo.toml`, via `embed-resource` (mesma versão já usada pelo GPUI; requer o `rc.exe` do Windows SDK). Sem assinatura de código: o SmartScreen avisa na primeira execução e o LEIA-ME explica como seguir. Instalador (Inno Setup/MSI) e assinatura ficam para depois, se necessários.

## Fatos técnicos levantados

- GPUI no Windows usa DirectX 11; Zed afirma disponibilidade desde o Windows 7, inclusive em VMs. Windows 10 não é declarado oficialmente como testado. Comportamento sem GPU (WARP/RDP) não verificado.
- Não há abordagem conhecida para rodar app GPUI em container.
- `gpui-kit` / `gpui-component` (Longbridge): pré-1.0, tabela com rolagem virtual para centenas de milhares de linhas.
- I/O: `polars` (csv/tsv/parquet), `calamine` (ler xlsx), `rust_xlsxwriter` (escrever xlsx). CSV: ler colunas de PII como texto para não perder zeros à esquerda.
- FPE: crate `fpe` implementa só FF1; NIST SP 800-38G Rev.1 (2º rascunho, 2025) remove o FF3. FF1 inseguro em domínios pequenos.
