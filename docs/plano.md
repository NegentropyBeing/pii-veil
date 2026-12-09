# Plano de execução

App desktop em Rust para blindar PII em arquivos tabulares (.csv, .tsv, .parquet, .xlsx), preservando tipos e vícios de estrutura. As decisões de referência (D#) estão em `docs/decisoes.md`.

## Visão geral

| Fase | Entrega | Critério de aceite (você valida) |
|---|---|---|
| 0. Fundações | Workspace Rust em três partes, testes automáticos, app GPUI mínimo | Abre no Windows 10 e no Windows 11 |
| 1. Protótipo | HTML clicável: 5 telas + Reverter, claro/escuro, PT/EN | Interface aprovada |
| 2. Leitura e escrita | csv/tsv/parquet/xlsx com ida e volta idêntica; detecção de colunas suspeitas | Seus arquivos reais abrem e salvam sem alteração |
| 3. Técnicas simples | Redação, embaralhamento entre linhas, ruído, temperar | Uso pela linha de comando |
| 4. Substituição | Matrizes de nome, CPF/CNPJ, máscaras customizadas, consistência | Uso pela linha de comando |
| 5. Criptografia | Cifragem reversível e irreversível, chaves, bloqueio de campos curtos, Reverter | Cifrar → reverter → idêntico |
| 6. App GPUI | Telas aprovadas na fase 1 sobre o núcleo pronto | Uso real |
| 7. Distribuição | Executável para Windows 10 e 11 | Instalação na outra máquina |

As fases 0 e 1 podem andar em paralelo. A partir da fase 3 o núcleo já é utilizável pela linha de comando.

## Fase 0 — Fundações

- Workspace Cargo com três crates (D28):
  - `nucleo` — biblioteca: leitura/escrita, técnicas, receita, relatório. Sem dependência de interface.
  - `cli` — executa uma receita sobre arquivos.
  - `app` — interface GPUI (via `gpui-kit`) sobre o `nucleo`.
- Versões exatas fixadas; `Cargo.lock` versionado (bibliotecas pré-1.0).
- Qualidade: `cargo fmt`, `cargo clippy`, `cargo test`; testes baseados em propriedades (`proptest`) prontos para uso (D33).
- Regras de vazamento ativas desde o início (D32): `.gitignore` de dados, pasta `exemplos/` só com dados fictícios, política de "nunca logar valores".
- App GPUI mínimo: uma janela com uma tabela de exemplo e alternância claro/escuro. Testar no Windows 11 e no Windows 10 (D31).

**Aceite:** o app mínimo abre e rola a tabela nas duas máquinas.

## Fase 1 — Protótipo de interface (D27)

- HTML clicável, com dados fictícios, cobrindo:
  1. Abrir arquivos (seleção múltipla, D22; aviso de perdas no xlsx, D12).
  2. Prévia (amostra; colunas suspeitas de PII pré-marcadas).
  3. Configurar por coluna: técnica, parâmetros, máscara (tooltip de sintaxe, D16), interruptor de consistência (tooltip, D13).
  4. Executar: progresso, escolha de pasta e nome do arquivo de saída (D24), exibição única da chave (D17).
  5. Relatório.
  - Modo Reverter: arquivo tratado + receita + chave → original.
- Modo claro/escuro (D26, D29) e PT/EN (D25, D30).

**Aceite:** você navega pelo protótipo e aprova (ou pede ajustes) antes da fase 6.

## Fase 2 — Leitura e escrita

- CSV/TSV via `polars`, lendo as colunas como texto quando necessário para preservar zeros à esquerda e vícios (D3).
- Parquet via `polars`, preservando os tipos nativos.
- XLSX: leitura com `calamine`, escrita com `rust_xlsxwriter`; todas as abas, formatos de número e data; fórmulas gravadas como valor; inventário do que se perde para o aviso (D12).
- Detecção de colunas suspeitas de PII: pelo nome da coluna (nome, cpf, email, telefone, matrícula…) e por padrões numa amostra.
- Testes de ida e volta por formato (D33).

**Aceite:** arquivos reais seus (fora do repositório) abrem e salvam sem alteração; colunas suspeitas detectadas de forma sensata.

## Fase 3 — Técnicas simples

- Redação (D8): símbolo fixo em texto; valor fixo ou nulo em número e data.
- Embaralhamento entre linhas (D7): permutação dos valores não nulos; nulos permanecem no lugar.
- Ruído (D9, D20): percentual, absoluto ou desvio padrão; arredondamento ao tipo; limites opcionais.
- Temperar (D10, D21): reduzir precisão, reescalar dispersão, aplicar peso.
- Receita (D24): formato de arquivo de configuração, sem chave nem dados originais; a `cli` executa a partir dela.
- Relatório (D24) sem valores de dados (D32).
- Testes de propriedade da regra de ouro por técnica (D33).

**Aceite:** você trata um arquivo pela linha de comando e confere o resultado.

## Fase 4 — Substituição

- Matrizes de primeiros nomes (com gênero) e sobrenomes brasileiros de fontes públicas (D14); preserva partes, partículas, caixa, acentos e gênero.
- CPF/CNPJ com dígitos verificadores forçados a ficar errados (D15).
- Linguagem de máscara por coluna e sugestão automática da máscara a partir de amostra (D16).
- Interruptor de consistência por coluna, válido dentro da execução e entre os arquivos dela (D13, D22).

**Aceite:** nomes e documentos plausíveis, nenhum CPF/CNPJ válido gerado (verificado por teste), consistência ligada/desligada funcionando.

## Fase 5 — Criptografia

- Cifragem reversível FF1 (crate `fpe`) com preservação de formato (D4).
- Cifragem irreversível: mesma técnica com chave aleatória descartada (D5).
- Chaves (D17, D18): chave aleatória exibida uma única vez **ou** senha com Argon2id; uma chave por execução com sub-chaves por coluna; nada gravado em disco.
- Bloqueio de colunas com domínio abaixo de 1 milhão de valores, com explicação (D19).
- Valores curtos em coluna cifrável: cifrar mesmo assim (padrão) ou redigir, à escolha do usuário; contagem no relatório (D35).
- Modo Reverter na `cli`.
- Higiene de segredos: zerar chaves da memória após o uso; nunca logar (D32).

**Aceite:** cifrar → reverter devolve exatamente o original; chave errada não reverte; campos curtos bloqueados.

## Fase 6 — App GPUI

- Implementar as telas aprovadas na fase 1 sobre o `nucleo`.
- Tabela de prévia com rolagem virtual (`gpui-component`).
- Tema claro/escuro e PT/EN.
- Execução em segundo plano com progresso, sem travar a interface.

**Aceite:** você executa o fluxo completo e o modo Reverter pela interface com arquivos reais.

## Fase 7 — Distribuição

- Executável Windows (portátil ou instalador) testado no Windows 10 e no Windows 11.
- A `cli` como caminho para container/automação, a ser detalhado quando for o momento (D1).

**Aceite:** instalação e uso na outra máquina.

## Pontos a definir durante a execução

- Fonte e licença das listas de nomes e sobrenomes (D14).
- Formato da receita (TOML ou JSON) e do relatório (texto ou HTML).
