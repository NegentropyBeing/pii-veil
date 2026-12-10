<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/pii-veil-flag-dark.png">
    <img alt="pii-veil" src="docs/imagens/pii-veil-flag-light.png" width="640">
  </picture>
</p>

# pii-veil

**Blinda dados pessoais (PII) em arquivos tabulares sem mexer no resto.**

O pii-veil é um aplicativo para Windows, com interface gráfica e linha de comando, que trata as colunas com dados pessoais de arquivos **CSV, TSV, Parquet e planilhas** (`.xlsx`, `.xls`, `.xlsm`, `.xlsb`, `.ods`). Para cada coluna você escolhe uma técnica: redação, embaralhamento, ruído, temperar, substituição por valores fictícios, cifragem reversível ou irreversível. O resultado é um arquivo **com a mesma estrutura, os mesmos tipos e os mesmos vícios de escrita do original**, pronto para ser analisado ou compartilhado.

- **Tudo roda na sua máquina.** Nenhum dado sai do computador.
- **O original nunca é alterado.** O resultado é sempre um arquivo novo.
- **Os cruzamentos continuam funcionando.** O mesmo CPF ou o mesmo nome vira o mesmo substituto em todas as tabelas tratadas juntas, então joins e contagens se mantêm (veja [Manter cruzamentos entre tabelas](#manter-cruzamentos-entre-tabelas)).
- **Nada vaza pelos lados.** Relatórios, mensagens de erro e logs nunca contêm valores dos dados, só nomes de colunas e contagens.

---

## Sumário

1. [A regra de ouro](#a-regra-de-ouro)
2. [Instalação](#instalação)
3. [Uso rápido](#uso-rápido)
4. [Conceitos](#conceitos)
5. [As técnicas, em detalhe](#as-técnicas-em-detalhe)
   - [Redação](#1-redação)
   - [Embaralhamento entre linhas](#2-embaralhamento-entre-linhas)
   - [Injeção de ruído](#3-injeção-de-ruído)
   - [Temperar](#4-temperar)
   - [Substituição por lógicas](#5-substituição-por-lógicas) (nomes, CPF, CNPJ, máscaras)
   - [Cifragem reversível](#6-cifragem-reversível)
   - [Cifragem irreversível](#7-cifragem-irreversível)
   - [Comparação rápida](#comparação-rápida)
6. [Detecção de colunas suspeitas](#detecção-de-colunas-suspeitas)
7. [Formatos de arquivo](#formatos-de-arquivo)
8. [Segurança e privacidade](#segurança-e-privacidade)
9. [Referência da receita](#referência-da-receita)
10. [Linha de comando](#linha-de-comando)
11. [Desenvolvimento](#desenvolvimento)
12. [Limitações conhecidas](#limitações-conhecidas)

---

## A regra de ouro

O pii-veil não "limpa" nem corrige dados. Ele troca **só** o que é pessoal e deixa o resto exatamente como estava:

- **Fora das colunas tratadas, nada muda.** Num CSV, os bytes das colunas não tratadas, as aspas, os fins de linha (CRLF/LF/CR), o BOM, a codificação e as linhas irregulares saem idênticos.
- **Nas colunas tratadas, o valor novo imita o antigo:**
  - mantém o tipo (número continua número, data continua data);
  - mantém a classe de cada caractere (dígito vira dígito, maiúscula vira maiúscula);
  - mantém a pontuação e os espaços no lugar;
  - mantém os nulos como nulos;
  - **mantém os erros de digitação**: um CPF digitado com 10 dígitos continua com 10 dígitos.
- **Valores que não podem ser interpretados** no tipo da coluna (como `31/02/2020` numa coluna de datas) ficam como estão e aparecem no relatório como "ignorados".

A ideia é que quem analisar o arquivo tratado encontre os mesmos padrões, formatos e imperfeições do original, só sem as pessoas.

---

## Instalação

### Pacote portátil (Windows 10 e 11)

1. Baixe o `.zip` do pacote e extraia numa pasta qualquer.
2. Abra `pii-veil-app.exe` (interface gráfica) ou use `pii-veil.exe` (linha de comando).

Não há instalador nem dependências: o runtime do C já está embutido. Como o executável não é assinado, o Windows SmartScreen pode exibir um aviso na primeira execução.

O pacote traz:
- `pii-veil-app.exe`: a interface gráfica.
- `pii-veil.exe`: a linha de comando.
- `LEIA-ME.txt`: em português e inglês.
- `exemplos\`: arquivos e receitas fictícios para experimentar.

### Compilar a partir do código

Requisitos: [rustup](https://rustup.rs) (a versão do Rust é fixada pelo projeto em `rust-toolchain.toml`) e, no Windows, o Windows SDK (o `rc.exe` embute o ícone no executável).

```powershell
git clone <url-do-repositório> pii-veil
cd pii-veil
cargo build --release --locked
# target\release\pii-veil-app.exe  e  target\release\pii-veil.exe
```

Para gerar o pacote portátil: `empacotamento\empacotar.ps1`.

---

## Uso rápido

### Pela interface

O aplicativo é um assistente em cinco etapas:

1. **Abrir:** escolha um ou mais arquivos. Se algum for planilha, o app mostra antes o que se perde ao regravá-la (cores, gráficos etc.; veja [Formatos](#formatos-de-arquivo)).
2. **Prévia:** veja os dados. As colunas suspeitas de conter PII já vêm marcadas, com o motivo, mas a decisão é sempre sua. A marcação vale pelo **nome da coluna** em todos os arquivos abertos.
3. **Configurar:** para cada coluna marcada, escolha a técnica e os parâmetros. O app só oferece técnicas compatíveis com o tipo da coluna e mostra um **"antes → depois"** com os primeiros valores. Também é aqui que se carrega ou salva uma receita.
4. **Executar:** escolha a pasta e o nome das saídas e, se houver cifragem reversível, como criar a chave (gerada ou por senha). A execução roda em segundo plano, com barra de progresso.
5. **Relatório:** resumo do que foi feito, sem nenhum valor dos dados. Se uma chave foi gerada, ela aparece **uma única vez**.

O **modo Reverter**, no topo da janela, recupera os valores originais de um arquivo tratado com cifragem reversível.

A interface está em português e inglês e tem tema claro e escuro. Na primeira abertura ela segue o idioma e o tema do Windows; as escolhas manuais ficam salvas em `%APPDATA%\pii-veil\preferencias.toml`.

### Pela linha de comando

```powershell
# 1. Ver o que há no arquivo (não altera nada)
pii-veil inspecionar exemplos\pacientes.csv

# 2. Tratar conforme uma receita
pii-veil executar --receita exemplos\receita-redacao.toml exemplos\pacientes.csv

# 3. Se houve cifragem reversível: recuperar com a receita gravada e a chave
pii-veil reverter --receita exemplos\pacientes_tratado.receita.toml exemplos\pacientes_tratado.csv
```

Saída de `inspecionar` para o arquivo de exemplo:

```
exemplos\pacientes.csv — UTF-8, delimitador ';', 6 registro(s)
  coluna       tipo       nulos  suspeita de PII
  id_paciente  inteiro        0  —
  nome         texto          0  ⚠ nome de pessoa (nome + conteúdo)
  cpf          texto          0  ⚠ CPF (nome + conteúdo)
  nascimento   data           1  ⚠ data de nascimento (nome da coluna)
  sexo         texto          0  —
  cidade       texto          0  —
  email        texto          1  ⚠ e-mail (nome + conteúdo)
  salario      decimal        1  —
  matricula    texto          0  ⚠ identificador com padrão fixo (nome + conteúdo)  [máscara: #######A]
  5 coluna(s) suspeita(s). A decisão é sempre sua.
```

A seção [Linha de comando](#linha-de-comando) descreve todos os comandos e opções.

---

## Conceitos

### Receita

A **receita** é a configuração de uma execução: quais colunas tratar e como. É um arquivo TOML que você pode escrever à mão, salvar pela interface e reaplicar a outros arquivos:

```toml
versao = 1

[[colunas]]
nome = "cpf"
tecnica = "substituicao"
substituto = "cpf"

[[colunas]]
nome = "salario"
tecnica = "ruido"
percentual = 5
minimo = 0
```

- Cada coluna é identificada pelo **nome no cabeçalho** e vale em todos os arquivos da execução que tenham essa coluna.
- Campos desconhecidos, campos de outra técnica ou valores fora da faixa são recusados com uma mensagem clara, que indica linha e coluna da receita.
- Os nomes dos campos e valores ficam sempre em português, qualquer que seja o idioma da interface.

A [referência da receita](#referência-da-receita) lista todos os campos.

### O que cada execução grava

| Arquivo | Conteúdo |
|---|---|
| `<nome>_tratado.<ext>` | O arquivo tratado, no mesmo formato do original (planilhas antigas viram `.xlsx`) |
| `<nome>_tratado.relatorio.md` | O relatório: o que foi feito em cada coluna, contagens, avisos e perdas, **sem valores** |
| `<nome>_tratado.receita.toml` | A receita usada. Se houve cifragem reversível, inclui a seção `[cifra]`, **sem a chave**, necessária para reverter |

Regras de segurança da gravação:
- **O original nunca é sobrescrito.**
- **Tudo é validado antes de gravar.** Se algo falha (coluna inexistente, parâmetro inválido, chave errada), nenhum arquivo é escrito.
- Arquivos de saída que já existem são recusados, a menos que você peça para sobrescrever (`--sobrescrever` na linha de comando).

### Tipos de coluna

Cada coluna tem um tipo lógico: **texto**, **inteiro**, **decimal** ou **data**. O tipo decide quais técnicas se aplicam e como o valor novo é escrito.

- **CSV/TSV e planilhas:** o tipo é inferido dos valores.
  - Datas: `AAAA-MM-DD` ou `DD/MM/AAAA`.
  - Inteiros: só dígitos, com sinal opcional.
  - Decimais: `1234,56` ou `1234.56`.
  - Inteiros e decimais misturados dão decimal; qualquer outra mistura dá texto.
  - **Um zero à esquerda (`0123`) ou mais de 18 dígitos fazem a coluna ser texto.** Isso protege identificadores como CPF, CEP e matrícula.
- **Parquet:** o tipo vem do esquema do arquivo.
- **Forçar o tipo:** `tipo = "texto"` na receita força um tipo diferente do inferido. É útil, por exemplo, para uma coluna de CPFs só com dígitos que seria inferida como inteiro.

### Consistência e colunas ligadas

Algumas técnicas podem ser **consistentes**: o mesmo valor original vira sempre o mesmo substituto. Assim, contagens, agrupamentos e cruzamentos entre tabelas continuam funcionando no arquivo tratado.

A consistência vale entre **colunas ligadas**, inclusive em arquivos diferentes da mesma execução. Se `pacientes.csv` tem `cpf` e `exames.csv` tem `cpf_paciente`, e as duas colunas usam a mesma técnica e o mesmo tipo de substituto, o mesmo CPF vira o mesmo substituto nos dois arquivos, e o cruzamento continua possível.

| Técnica | Ligação padrão | Como separar |
|---|---|---|
| Substituição | Colunas com o mesmo `substituto` (com máscara: só as com a **mesma máscara**) | `grupo = "outro nome"` |
| Cifragem reversível | Todas as colunas cifradas | `grupo = "outro nome"` |
| Cifragem irreversível | Todas, se `consistente = true` (padrão) | `grupo`, ou `consistente = false` |
| Redação, embaralhamento, ruído, temperar | Não se aplica | — |

**O custo da consistência:** ela preserva a frequência de cada valor. Se um paciente aparece 40 vezes, o substituto dele também aparece 40 vezes. Com `consistente = false`, cada ocorrência recebe um substituto independente: é mais seguro, mas contagens e cruzamentos deixam de funcionar.

#### Manter cruzamentos entre tabelas

Para que os arquivos tratados continuem cruzáveis entre si, com o mesmo paciente com o mesmo nome fictício e o mesmo CPF fictício em todas as tabelas, **trate todos os arquivos numa única execução**: abra-os juntos na interface ou passe-os juntos na linha de comando.

```powershell
pii-veil executar --receita exemplos\receita-substituicao.toml exemplos\pacientes.csv exemplos\exames.csv
```

| Arquivo › coluna | Antes | Depois (ilustrativo) |
|---|---|---|
| `pacientes.csv` › `cpf` | `123.456.789-09` | `432.617.638-37` |
| `exames.csv` › `cpf_paciente` | `123.456.789-09` | `432.617.638-37` |
| `pacientes.csv` › `cpf` | `98765432100` | `80878676957` |
| `exames.csv` › `cpf_paciente` | `98765432100` | `80878676957` |

O mesmo CPF original recebe os mesmos dígitos nas duas tabelas (e, se um arquivo o escreve com pontuação e o outro sem, cada um mantém a sua forma), e um `JOIN` pelo CPF tratado dá o mesmo resultado que daria nos originais. O mesmo vale para os nomes e para a `matricula`, que existe nos dois arquivos.

**Até onde vai a consistência:**

| Técnica | Na mesma execução (todos os arquivos) | Entre execuções diferentes |
|---|---|---|
| Substituição | ✅ | ❌ A tabela original → substituto é descartada no fim; a próxima execução sorteia outros substitutos |
| Cifragem reversível | ✅ | ✅ Com a **mesma chave** (`--chave`) ou a **mesma senha** com a receita gravada da execução anterior (veja [Chaves](#chaves)) |
| Cifragem irreversível | ✅ | ❌ A chave é aleatória e descartada |

Assim:
- **Os arquivos chegam juntos:** use qualquer técnica consistente numa execução só.
- **Os arquivos chegam em momentos diferentes** (uma carga nova todo mês, por exemplo): use cifragem reversível e reaproveite a chave ou a senha. Os valores saem com o mesmo formato do original, mas cifrados, e não como nomes ou CPFs fictícios. Guarde a chave com cuidado: quem a tem recupera os originais.

**Cuidados:**
- **A consistência é pelo valor, não pela pessoa.** Dois homônimos recebem o mesmo nome fictício, e uma pessoa escrita de dois jeitos (`Maria Souza` e `Maria de Souza`) recebe dois. Para ligar registros, prefira um identificador (CPF, matrícula) ao nome.
- **Colunas ligadas precisam do mesmo substituto** (e, com máscara, da mesma máscara). Um `grupo` diferente separa a ligação de propósito: no exemplo, `medico` usa `grupo = "medicos"`, e uma pessoa que é médica e paciente recebe nomes diferentes em cada papel.
- **O relatório conta as colisões.** Se o espaço de substitutos é pequeno, originais diferentes podem receber o mesmo substituto (veja [Substitutos distintos](#substitutos-distintos-para-originais-distintos)), e o cruzamento pode juntar registros que não deveriam se juntar.

---

## As técnicas, em detalhe

Cada técnica tem: o que faz, quando usar, tipos aceitos, parâmetros, um exemplo e a lógica por dentro. Os exemplos de saída com sorteio são **ilustrativos**: cada execução sorteia de novo.

### 1. Redação

**O que faz:** apaga o conteúdo, mantendo a forma. Em texto, cada letra e dígito vira um símbolo fixo; em números e datas, o valor vira um valor fixo ou nulo.

**Quando usar:** quando o conteúdo não importa para a análise, mas a presença e o formato do dado importam (e-mails, observações, documentos).

**Tipos:** todos. **Reversível:** não.

| Parâmetro | Tipos | Padrão | Descrição |
|---|---|---|---|
| `simbolo` | texto | `"*"` | Um único caractere visível, que não pode ser aspas nem o delimitador do arquivo |
| `substituir_por` | número, data | `"fixo"` | `"fixo"` ou `"nulo"` |
| `valor_fixo` | número, data | `0`; data `01/01/1900` ou `1900-01-01` | O valor fixo. Precisa ser do tipo da coluna; a data padrão segue o formato da coluna |

```toml
[[colunas]]
nome = "email"
tecnica = "redacao"
simbolo = "#"
```

| Antes | Depois |
|---|---|
| `Maria da Silva` | `***** ** *****` |
| `123.456.789-09` | `***.***.***-**` |
| `maria.souza@email.com` (com `simbolo = "#"`) | `#####.#####@#####.###` |
| `4520,50` (decimal, padrão) | `0` |
| `14/03/1985` (data, padrão) | `01/01/1900` |
| *(nulo)* | *(nulo)* |

**Lógica:**
- **Texto:** cada caractere alfanumérico (letras de qualquer alfabeto e dígitos) vira o símbolo. Espaços, pontuação e outros caracteres ficam onde estão, e o comprimento em caracteres se mantém.
- **Números e datas:** todo valor não nulo vira o valor fixo, ou vira nulo com `substituir_por = "nulo"`. Os nulos continuam nulos.

### 2. Embaralhamento entre linhas

**O que faz:** troca os valores da coluna de linha. Cada valor continua existindo no arquivo, mas em outra linha.

**Quando usar:** quando a **distribuição** da coluna importa (média, histograma, contagens), mas o vínculo com o resto da linha não.

**Tipos:** todos. **Parâmetros:** nenhum. **Reversível:** não.

```toml
[[colunas]]
nome = "cidade"
tecnica = "embaralhamento"
```

| Linha | Antes | Depois (ilustrativo) |
|---|---|---|
| 1 | Campinas | Jundiaí |
| 2 | São Paulo | Sorocaba |
| 3 | *(nulo)* | *(nulo)* |
| 4 | Sorocaba | Campinas |
| 5 | Jundiaí | São Paulo |

**Lógica:**
- Os valores **não nulos** da coluna são sorteados numa nova ordem (permutação uniforme, com entropia do sistema) e redistribuídos entre as mesmas posições não nulas.
- **Nulos ficam no lugar.**
- O conjunto de valores é exatamente o mesmo, então média, soma, mínimo, máximo, contagens e distribuição da coluna ficam **idênticos**. O que se perde é a correlação com as demais colunas.
- Cada coluna embaralhada é sorteada de forma independente.

### 3. Injeção de ruído

**O que faz:** soma um desvio aleatório a cada número ou data.

**Quando usar:** para esconder valores exatos (salário, idade, datas) mantendo médias e tendências aproximadas.

**Tipos:** inteiro, decimal, data. **Reversível:** não.

Informe **exatamente uma** das três intensidades:

| Parâmetro | Números | Datas | Fórmula do desvio |
|---|---|---|---|
| `percentual` | ±p% do próprio valor | não se aplica | `|x| × p/100 × U(−1, 1)` |
| `absoluto` | ± a unidades | ± a dias | `a × U(−1, 1)` |
| `desvio_padrao` | desvio padrão s | s dias | `s × N(0, 1)` |

`U(−1, 1)` é um sorteio uniforme entre −1 e 1; `N(0, 1)` é uma normal padrão, obtida por Box–Muller.

| Parâmetro opcional | Tipos | Descrição |
|---|---|---|
| `minimo`, `maximo` | números | Limites do resultado (ex.: idade nunca negativa). `minimo` não pode passar de `maximo` |

```toml
[[colunas]]
nome = "salario"
tecnica = "ruido"
percentual = 5
minimo = 0
```

| Antes | Depois (ilustrativo) |
|---|---|
| `4520,50` | `4421,04` |
| `7810,00` | `7811,68` |
| `37` (inteiro, `absoluto = 3`) | `39` |
| `14/03/1985` (`absoluto = 10`) | `19/03/1985` |
| `31/02/2020` (data impossível) | `31/02/2020` (ignorado, contado no relatório) |

**Lógica:**
1. O valor é lido junto com a sua **forma de escrita**: separador decimal (`,` ou `.`), número de casas, sinal `+` explícito e espaços em volta.
2. Sorteia-se o desvio pela fórmula da intensidade escolhida.
3. Em colunas inteiras, o resultado é arredondado ao inteiro mais próximo.
4. Aplicam-se `minimo` e `maximo`.
5. O valor é escrito **na mesma forma** do original: `4520,50` continua com vírgula e duas casas; nunca aparece `-0`.

Em datas, o desvio é em **dias inteiros** e a data volta no mesmo formato (`DD/MM/AAAA` ou `AAAA-MM-DD`).

### 4. Temperar

**O que faz:** ruído **direcionado**. Em vez de somar um desvio aleatório, transforma a coluna de forma controlada: reduz a precisão, comprime ou expande a dispersão em torno da média, ou aplica um peso.

**Quando usar:** para generalizar dados (faixas de idade, mês em vez de dia) ou ajustar a variabilidade sem mudar a média.

**Tipos:** inteiro, decimal, data. **Reversível:** não. O parâmetro `forma` é obrigatório.

#### `forma = "precisao"`: reduzir a precisão

| Parâmetro | Tipos | Descrição |
|---|---|---|
| `multiplo` | números | Arredonda para múltiplos deste valor (maior que zero) |
| `arredondamento` | números | `"proximo"` (padrão) ou `"abaixo"` (faixas pelo limite inferior) |
| `truncar` | datas | `"mes"` (primeiro dia do mês) ou `"ano"` (1º de janeiro) |

| Configuração | Antes | Depois |
|---|---|---|
| `multiplo = 100` | `4520,50` | `4500,00` |
| `multiplo = 5`, `arredondamento = "abaixo"` | `37`, `39`, `40` | `35`, `35`, `40` |
| `truncar = "mes"` | `14/03/1985` | `01/03/1985` |
| `truncar = "ano"` | `2001-12-31` | `2001-01-01` |

Lógica: `round(x / m) × m` ou, com `"abaixo"`, `floor(x / m) × m`. Com `"abaixo"`, o valor representa a faixa pelo seu limite inferior: idade 37 com múltiplo 5 vira 35, a faixa 35–39. O tipo e a forma de escrita são mantidos (`4500,00` continua com duas casas).

#### `forma = "dispersao"`: reescalar a dispersão

| Parâmetro | Descrição |
|---|---|
| `fator` | ≥ 0. Abaixo de 1 aproxima os valores da média; acima de 1 afasta |

Lógica: `novo = média + (x − média) × fator`, onde a média é a dos valores interpretáveis da coluna. **A média se mantém** e o desvio padrão é multiplicado pelo fator. Com `fator = 0`, todos os valores viram a média.

| Antes (média 25) | `fator = 0.5` |
|---|---|
| `10`, `20`, `30`, `40` | `18`, `22`, `28`, `32` |

Os valores exatos seriam 17,5, 22,5, 27,5 e 32,5. Em colunas inteiras, metades são arredondadas para o par, o que mantém a soma (100) e a média (25) exatas.

#### `forma = "peso"`: aplicar um peso

| Parâmetro | Descrição |
|---|---|
| `fator` | ≥ 0. Multiplica todos os valores |

Exemplo: `fator = 1.1` transforma `100` em `110` e `-50` em `-55`. Não se aplica a datas.

### 5. Substituição por lógicas

**O que faz:** troca cada valor por um valor **fictício e plausível**, gerado por regras. O resultado parece real, mas não é de ninguém.

**Quando usar:** quando o arquivo tratado precisa parecer realista (testes de sistemas, demonstrações, treinamentos) ou quando é preciso manter cruzamentos entre tabelas (com consistência).

**Tipos:** texto e inteiro (nomes: só texto). **Reversível:** não.

| Parâmetro | Padrão | Descrição |
|---|---|---|
| `substituto` | obrigatório | `"nome"`, `"cpf"`, `"cnpj"` ou `"mascara"` |
| `mascara` | obrigatório com `"mascara"` | A máscara da coluna (veja abaixo) |
| `consistente` | `true` | O mesmo original vira sempre o mesmo substituto |
| `grupo` | — | Separa a ligação com outras colunas (só com `consistente = true`) |

#### Substitutos distintos para originais distintos

Com consistência, cada grupo de colunas ligadas tem uma **tabela em memória** (original → substituto), que existe só durante a execução e é descartada no fim; nada é gravado. A tabela também garante que **originais diferentes recebam substitutos diferentes**:
- para cada original novo, sorteia-se um substituto; se ele já foi usado, sorteia-se de novo, até 64 tentativas;
- se o espaço de substitutos é pequeno demais (ex.: centenas de nomes de uma palavra só), a colisão é aceita e **contada no relatório**, porque contagens de valores distintos podem diminuir.

#### `substituto = "nome"`

| Antes | Depois (ilustrativo) |
|---|---|
| `Maria da Silva Souza` | `Fernanda Lopes` |
| `JOÃO PEREIRA` | `ANTÔNIO DOS SANTOS PINHEIRO` |
| `ana` | `kelly` |
| `Dr. Paulo Mendes` | `Dr. Gustavo Ribeiro Lima` |
| `Beatriz Lima` (sem acento) | `Leticia Gomes` (sem acento) |

Os nomes gerados são **prováveis**, não cópias da estrutura do original:
- **Gênero:** o primeiro nome gerado tem o mesmo gênero do original. O gênero é procurado nas matrizes de nomes; um nome fora delas é considerado feminino se termina em "a" e masculino nos demais casos.
- **Número de palavras:** um nome de uma palavra continua com uma palavra. Um nome com mais de uma palavra ganha 1 sobrenome (40% das vezes) ou 2 sobrenomes distintos (60%).
- **Partículas** (`da`, `de`, `dos`…) só aparecem antes dos sobrenomes que costumam tê-las ("da Silva", "dos Santos", "de Souza"), com 50% de chance. O número de letras e de partes do original não é copiado.
- **Mantidos do original:**
  - o título inicial (`Dr.`, `Dra.`, `Sr.`, `Sra.`);
  - a caixa (TUDO MAIÚSCULO, tudo minúsculo, ou normal);
  - a presença ou ausência de acentos (sem acento no original, sem acento no resultado);
  - os espaços nas pontas.
- **Consistência:** a chave da tabela ignora caixa, acentos e espaços repetidos. Assim, `JOÃO PEREIRA` e `João Pereira` são a mesma pessoa e recebem o mesmo substituto, cada um na sua caixa.
- **Matrizes:** 100 primeiros nomes femininos, 100 masculinos e 140 sobrenomes, compilados a partir de nomes frequentes no Brasil (referência: ranking público do Censo 2010 do IBGE).

#### `substituto = "cpf"` e `substituto = "cnpj"`

| Antes | Depois (ilustrativo) |
|---|---|
| `123.456.789-09` | `432.617.638-37` |
| `98765432100` | `80878676957` |
| `111.222.333-4` (10 dígitos, vício) | `557.003.411-1` |
| `12.ABC.345/01DE-35` (CNPJ alfanumérico) | `48.QXT.902/77KB-61` |

**Lógica:**
1. **Forma preservada:** cada dígito vira um dígito sorteado e cada letra vira uma letra sorteada; a pontuação fica no lugar. Em colunas inteiras, o primeiro dígito não vira zero (o que mudaria o tipo).
2. **Nunca um documento válido:** quando o resultado tem o tamanho de um documento real (11 dígitos de CPF; 14 caracteres de CNPJ), o pii-veil calcula os dígitos verificadores **corretos** e sorteia os dois últimos até serem **diferentes** deles. O substituto nunca passa numa validação e nunca coincide com um CPF ou CNPJ real.
   - **CPF:** `d₁ = (Σ dᵢ × (11 − i), i = 1…9) × 10 mod 11 mod 10`; `d₂` igual, sobre os 10 primeiros dígitos com pesos 11 a 2.
   - **CNPJ:** cada caractere vale o seu código ASCII − 48 (vale para o CNPJ alfanumérico da Receita Federal); pesos `5 4 3 2 9 8 7 6 5 4 3 2` e `6 5 4 3 2 9 8 7 6 5 4 3 2`; resto < 2 dá 0, senão 11 − resto.
3. **Vícios mantidos:** documentos com tamanho errado continuam com o mesmo tamanho errado.
4. **Consistência pela forma:** a chave são só os caracteres alfanuméricos, então `123.456.789-09` e `12345678909` são o mesmo CPF e recebem os mesmos dígitos, cada um com a sua pontuação.

#### `substituto = "mascara"`: identificadores com padrão próprio

Para identificadores que seguem um padrão (matrícula, prontuário, código de cliente), escreva uma **máscara** e o pii-veil gera valores que a seguem.

| Símbolo | Significado |
|---|---|
| `#` | um dígito |
| `A` | uma letra maiúscula |
| `a` | uma letra minúscula |
| `*` | uma letra (maiúscula ou minúscula) ou dígito |
| `[ABC]` | um caractere do conjunto |
| `[A-F]` | um caractere do intervalo (não pode ser invertido) |
| `\x` | o caractere `x` literal (ex.: `\#`) |
| qualquer outro | literal: aparece igual no resultado |

```toml
[[colunas]]
nome = "matricula"
tecnica = "substituicao"
substituto = "mascara"
mascara = "#######A"
```

| Máscara | Antes | Depois (ilustrativo) |
|---|---|---|
| `#######A` | `4829173K` | `3352338L` |
| `PR-####/[A-C]\#` | `PR-1234/B#` | `PR-8807/A#` |
| `#######A` | `12345A` (fora da máscara) | `90617Q` (caractere a caractere) |

**Lógica:**
- Um valor que **segue a máscara** (mesmo número de caracteres e cada um no seu conjunto ou igual ao literal) é gerado de novo pela máscara.
- Um valor que **não segue** (vício) é trocado caractere a caractere: dígito vira dígito, maiúscula vira maiúscula, minúscula vira minúscula, e o resto fica.
- Sem `grupo`, só ficam ligadas as colunas com **a mesma máscara**, para que matrícula e prontuário não se misturem.
- Erros de sintaxe (`[` sem `]`, intervalo invertido, conjunto vazio, `\` no fim, máscara sem nenhuma posição variável) são recusados com explicação.

**Sugestão automática:** `inspecionar` (e a interface) sugere a máscara de colunas de texto com cara de identificador, quando todas estas condições valem:
- ao menos 90% dos valores têm o mesmo comprimento;
- os valores são majoritariamente distintos;
- há ao menos duas posições variáveis.

Cada posição vira `#`, `A`, `a` ou `*`, e a pontuação constante vira literal. Exemplos: `#######A`, `###.###.###-##`, `AAA#A##`.

### 6. Cifragem reversível

**O que faz:** cifra cada valor **mantendo o formato**, de modo que quem tem a chave recupera o original pelo modo Reverter.

**Quando usar:** quando o dado precisa sair do ambiente protegido, mas talvez precise voltar. Por exemplo, para compartilhar uma base e depois reidentificar casos específicos.

**Tipos:** texto e inteiro. **Reversível:** sim, com a chave ou a senha. Sempre consistente.

| Parâmetro | Padrão | Descrição |
|---|---|---|
| `valores_curtos` | `"cifrar"` | O que fazer com valores de menos de 1 milhão de possibilidades: `"cifrar"` (proteção fraca) ou `"redigir"` (não voltam) |
| `grupo` | — | Sub-chave separada para este grupo de colunas |

```toml
[[colunas]]
nome = "cpf"
tecnica = "cifra_reversivel"
tipo = "texto"
```

| Antes | Cifrado | Revertido |
|---|---|---|
| `Maria da Silva Souza` | `Zcajf kl Fxjco Bisif` | `Maria da Silva Souza` |
| `JOÃO PEREIRA` | `XGÊF ZYKMPST` | `JOÃO PEREIRA` |
| `123.456.789-09` | `606.331.759-51` | `123.456.789-09` |
| `4829173K` | `1154995G` | `4829173K` |

#### Como funciona

**1. A forma do valor.** Cada posição recebe uma classe, que define o seu alfabeto:

| Classe | Alfabeto | Tamanho |
|---|---|---|
| dígito | `0`–`9` | 10 |
| primeiro dígito de coluna inteira (se não for 0) | `1`–`9` | 9 |
| maiúscula | `A`–`Z` | 26 |
| minúscula | `a`–`z` | 26 |
| maiúscula acentuada | `ÁÀÂÃÉÊÍÓÔÕÚÜÇ` | 13 |
| minúscula acentuada | `áàâãéêíóôõúüç` | 13 |
| qualquer outro (pontuação, espaço…) | literal: fica no lugar | — |

**2. O valor vira um número.** As posições variáveis formam um número em **base mista**, em que cada posição usa o tamanho do seu alfabeto. O **domínio** é o total de valores possíveis com aquela forma.

Exemplo com `4829173K`: sete dígitos e uma maiúscula dão um domínio de 10⁷ × 26 = 260.000.000 valores, e `4829173K` é um número entre 0 e 259.999.999.

**3. Cifragem com FF1.** O número é cifrado com **FF1**, o algoritmo de cifragem que preserva formato padronizado pelo NIST (SP 800-38G), sobre AES-256:
- o número é escrito em binário, com o menor número de bits que cobre o domínio (28 bits no exemplo, já que 2²⁸ = 268.435.456);
- o FF1 cifra esses bits e devolve outro número de 28 bits;
- se o resultado cair fora do domínio (acima de 259.999.999), cifra-se de novo, até cair dentro. Isso é o *cycle-walking*, que na média precisa de menos de 2 passadas.

**4. De volta à forma.** O número cifrado é reescrito na mesma forma: `1154995G`. Dígito continua dígito, maiúscula continua maiúscula, acentuada continua acentuada, e a pontuação fica no lugar.

**5. Separação de domínios.** O FF1 recebe um *ajuste* (*tweak*) que combina o grupo das colunas com o padrão de classes e literais do valor. Valores com formas diferentes (`123.456.789-09` e `12345678909`) ficam em domínios cifrados separados.

**Reverter** faz o caminho inverso com a mesma chave: decifra com FF1 (também com *cycle-walking*) e reescreve na mesma forma.

#### Chaves

Cada execução usa uma **chave mestra de 256 bits**, que pode vir de três jeitos:

| Modo | Como | Observação |
|---|---|---|
| **Chave gerada** (padrão) | Aleatória, exibida **uma única vez**: 64 dígitos hexadecimais em 8 grupos (`0868CC20-…`) | Inquebrável por força bruta. Guarde-a: ela não é gravada em lugar nenhum |
| **Senha** | Derivada com **Argon2id** (64 MiB de memória, 3 passadas, sal aleatório de 16 bytes) | Use uma senha longa (16 caracteres ou mais) |
| **Chave existente** | Uma chave de uma execução anterior | Mantém a consistência **entre execuções**: o mesmo valor dá o mesmo resultado |

- **Sub-chaves:** cada grupo de colunas ligadas usa uma sub-chave própria, `HMAC-SHA256(mestra, "pii-veil/v1/subchave|<grupo>")`.
- **A receita gravada** leva a seção `[cifra]` com o modo, o sal e os parâmetros do Argon2id (no modo senha) e um **verificador**, `HMAC(mestra, "pii-veil/v1/verificador")` truncado. O verificador permite recusar chave ou senha errada **sem guardar a chave** e não a revela.
- **Mesma senha, mesma chave:** com uma receita anterior em modo senha, o sal é reaproveitado, então a mesma senha produz a mesma chave e os resultados são consistentes entre execuções.

#### Domínio mínimo e valores curtos

O FF1 é **inseguro em domínios pequenos**: com poucos valores possíveis, a cifra vira um embaralhamento de poucas peças, que pode ser deduzido sem a chave. O pii-veil segue o mínimo de **1 milhão de valores possíveis** do rascunho da revisão do NIST SP 800-38G:

- **Coluna bloqueada:** se mais da metade dos valores de uma coluna têm menos de 1 milhão de possibilidades (ex.: `sexo` com `M`/`F`, códigos de 3 dígitos), a cifragem reversível é **recusada** nessa coluna. Use substituição, redação ou embaralhamento. `inspecionar` indica essas colunas com `[cifra reversível bloqueada]`.
- **Valores curtos numa coluna permitida** (ex.: o nome `ana`, com 26³ = 17.576 possibilidades):
  - `valores_curtos = "cifrar"` (padrão): são cifrados por uma **permutação com chave** do domínio (Fisher–Yates com fluxo SHA-256). São reversíveis, mas com **proteção fraca**, e o relatório informa quantos foram cifrados assim.
  - `valores_curtos = "redigir"`: viram `***` e **não poderão ser revertidos**. O relatório também conta quantos foram redigidos.

### 7. Cifragem irreversível

**O que faz:** usa a mesma cifra que preserva formato, mas com uma chave aleatória que **nunca sai da memória** e é descartada no fim da execução. Ninguém consegue reverter, nem você.

**Quando usar:** quando você precisa do formato e da consistência da cifragem (o mesmo valor dá sempre o mesmo resultado, dentro da execução), mas não precisa nunca recuperar o original.

**Tipos:** texto e inteiro. **Reversível:** não.

| Parâmetro | Padrão | Descrição |
|---|---|---|
| `consistente` | `true` | Com `true`, FF1 com a chave descartável: o mesmo valor dá o mesmo resultado nesta execução. Com `false`, cada posição é sorteada de forma independente a cada ocorrência |
| `grupo` | — | Sub-chave separada (só com `consistente = true`) |

| Antes | Depois (ilustrativo) |
|---|---|
| `maria.souza@email.com` | `xunqo.spxyv@xhtgr.vll` |
| `joao.p@email.com` | `nqgy.z@rxdym.jfb` |

### Comparação rápida

| Técnica | Tipos | Reversível | Mantém estatística da coluna | Consistente | Mantém formato |
|---|---|---|---|---|---|
| Redação | todos | não | não | — | sim (texto) |
| Embaralhamento | todos | não | **sim, exata** | — | sim |
| Ruído | inteiro, decimal, data | não | aproximada | não | sim |
| Temperar | inteiro, decimal, data | não | média (dispersão); faixas (precisão) | — | sim |
| Substituição | texto, inteiro | não | não | opcional (padrão: sim) | sim |
| Cifragem reversível | texto, inteiro | **sim** | não | sempre | sim |
| Cifragem irreversível | texto, inteiro | não | não | opcional (padrão: sim) | sim |

---

## Detecção de colunas suspeitas

O pii-veil sugere quais colunas parecem conter dados pessoais. São só sugestões: **a decisão é sempre sua**.

**Categorias:** nome de pessoa, CPF, CNPJ, RG, e-mail, telefone, CEP, endereço, data de nascimento e identificador com padrão fixo (matrícula, prontuário, cartão SUS…).

**Pelo nome da coluna.** O nome é dividido em palavras (`dtNascimento` vira `dt` e `nascimento`; acentos e maiúsculas são ignorados), e basta uma palavra conhecida:

| Categoria | Palavras |
|---|---|
| CPF / CNPJ | `cpf` / `cnpj` |
| E-mail | `email`, `mail` |
| Telefone | `telefone`, `tel`, `fone`, `celular`, `cel`, `whatsapp`, `phone`, `mobile` |
| CEP | `cep`, `zip`, `zipcode`, `postal` |
| RG | `rg`, `identidade` |
| Data de nascimento | `nascimento`, `nasc`, `aniversario`, `birth`, `birthday`, `birthdate`, `dob` |
| Identificador | `matricula`, `prontuario`, `cns`, `sus`, `passaporte`, `cnh`, `pis`, `nis`, `pasep`, `renavam`, `passport` |
| Endereço | `endereco`, `logradouro`, `address`, `rua` |
| Nome de pessoa | `nome`, `name`, `sobrenome`, `surname`, `fullname`, ou papéis como `medico`, `responsavel`, `mae`, `pai`, `titular`, `contato` |

No caso de nome de pessoa, palavras como `cidade`, `municipio`, `empresa`, `produto`, `exame`, `id`, `cod` e `numero` descartam a suspeita (`nome_cidade` e `id_paciente` não são marcadas).

**Pelo conteúdo.** Analisa os primeiros 1.000 valores não nulos da coluna. A categoria é atribuída quando ao menos 60% deles seguem o padrão (30% para nomes):

| Categoria | Padrão |
|---|---|
| E-mail | Um `@` com texto antes e depois, sem espaços |
| CNPJ | `##.###.###/####-##`, ou 14 caracteres com dígitos verificadores válidos |
| CPF | `###.###.###-##`, ou 11 dígitos com dígitos verificadores válidos, ou entre 10 e 12 dígitos com `.` e `-` (vício) |
| CEP | `#####-###` ou `##.###-###` |
| Telefone | De 8 a 13 dígitos com `(`, `-`, espaço ou `+`, que não pareça CPF nem CEP |
| Identificador | Valores do mesmo comprimento (6 ou mais), alfanuméricos com dígito, ao menos 90% distintos |
| Nome de pessoa | O primeiro nome (ignorando partículas e títulos) está numa lista de cerca de 150 nomes comuns |

- Colunas de **data** só são detectadas pelo nome: pelo conteúdo, não há como distinguir uma data de nascimento de uma data de exame.
- **Quando nome e conteúdo discordam, vale o conteúdo.** A saída indica se a suspeita veio do nome, do conteúdo ou dos dois.

---

## Formatos de arquivo

O formato é identificado **pelo conteúdo**, não pela extensão. Assim, um `.xls` exportado por um sistema que na verdade é um CSV é tratado como CSV e gravado de volta idêntico, com a mesma extensão.

| Entrada | Saída | O que se preserva |
|---|---|---|
| **CSV / TSV** | Mesmo formato | Tudo: o arquivo nunca é reescrito, só os bytes dos campos tratados são trocados |
| **Parquet** | Parquet | Esquema, tipos nativos e compressão. Colunas compostas (listas, estruturas) atravessam intactas |
| **`.xlsx`** | `.xlsx` | Abas, tipos de célula, formatos de número e data. Perdas listadas antes de tratar |
| **`.xls`, `.xlsm`, `.xlsb`, `.ods`** | **`.xlsx`** | Abas, valores e tipos. Não há biblioteca para gravar esses formatos; o aviso informa a mudança |
| HTML/XML com extensão de planilha | — | Recusado, com orientação para salvar como `.xlsx` ou `.csv` |

**Arquivo sem nenhuma coluna tratada é copiado byte a byte**, em qualquer formato. A exceção são as planilhas antigas, que sempre viram `.xlsx`.

### CSV e TSV

- **Codificação:** UTF-8 quando os bytes são UTF-8 válido; caso contrário, Windows-1252 (o padrão do Excel em português). A saída usa a mesma codificação.
- **Delimitador:** `,`, `;`, tab ou `|`. Vale o que mais aparece fora de aspas na primeira linha. Se ela não tem nenhum, o arquivo tem **uma coluna só**, e valores como `4520,50` não são divididos.
- **Nulos:** um campo vazio é nulo; `""` (aspas vazias) é texto vazio.
- **Tolerância a vícios:** aspas soltas, texto após a aspa de fechamento, aspas não fechadas e linhas com número diferente de campos são lidos sem erro e preservados.
- **Aspas:** um valor novo mantém as aspas do original e só ganha aspas quando passa a conter delimitador, aspas ou quebra de linha.

### Parquet

- Os tipos lógicos vêm do esquema:
  - inteiros (`Int8`…`UInt64`) são **inteiro**;
  - `Float*` e `Decimal*` são **decimal**;
  - `Date32` e `Date64` são **data**.
- Colunas de texto, booleanas e de horário também podem ser tratadas; o tipo delas é inferido dos dados.
- O valor tratado volta ao tipo nativo. Se não couber (ex.: redigir com `*` uma coluna de inteiros forçada como texto), a execução é recusada.

### Planilhas

- Todas as abas são lidas. A primeira linha de cada aba é o cabeçalho, e as colunas aparecem como `Aba › coluna`.
- Datas são lidas pelo calendário, inclusive em pastas no sistema de datas 1904 do Mac, e gravadas no sistema 1900.
- Fórmulas são gravadas como o valor calculado.
- **O que se perde ao regravar** é detectado no próprio arquivo e mostrado antes de tratar e no relatório:
  - fórmulas (com a quantidade);
  - cores, fontes e bordas;
  - gráficos, imagens e comentários;
  - tabelas do Excel e tabelas dinâmicas;
  - formatação condicional e validação de dados;
  - células mescladas, hiperlinks e nomes definidos;
  - macros (`.xlsm`);
  - larguras de coluna, alturas de linha e painéis congelados.

  Para `.xls`, `.xlsb` e `.ods` o inventário não é detalhado; aparece uma lista genérica de perdas possíveis.

Se a formatação importa, converta a planilha para `.csv` ou `.parquet` antes de tratar.

---

## Segurança e privacidade

- **100% local.** O pii-veil não faz nenhuma conexão de rede.
- **Sem valores fora do arquivo tratado.** Relatórios, mensagens de erro, receitas e logs contêm só nomes de arquivos, nomes de colunas e contagens. Isso é coberto por testes. Até um erro de leitura da receita mostra só a linha e a coluna, sem o texto.
- **A chave nunca é gravada.**
  - A chave gerada aparece uma única vez: na interface, numa janela sobre o relatório; na linha de comando, no stderr.
  - Na interface, o botão "Copiar" usa a área de transferência do Windows **fora do histórico (Win+V) e da sincronização na nuvem**. Ela é esvaziada após 30 segundos ou ao fechar o app, se nada mais tiver sido copiado.
  - Na linha de comando, chave e senha nunca vão por argumento: são digitadas sem eco ou lidas das variáveis `PII_VEIL_CHAVE` / `PII_VEIL_SENHA`.
- **Segredos apagados da memória.** Chaves, sub-chaves e senhas são zeradas quando deixam de ser usadas.
- **Sorteios com entropia do sistema.** Embaralhamento, ruído, substituição e chaves geradas não podem ser repetidos.
- **Tabelas de consistência só em memória.** A correspondência original → substituto é descartada no fim da execução.

---

## Referência da receita

```toml
versao = 1            # obrigatório; a versão atual é 1
idioma = "pt"         # opcional, informativo ("pt" ou "en")

[cifra]               # gravada pelo pii-veil; necessária para reverter (nunca contém a chave)
modo = "senha"        # "chave" ou "senha"
verificador = "…"     # confere a chave/senha sem revelá-la
sal = "…"             # modo senha
memoria_kib = 65536   # modo senha (Argon2id)
iteracoes = 3
paralelismo = 1

[[colunas]]           # uma tabela por coluna tratada
nome = "cpf"          # nome no cabeçalho (obrigatório)
tecnica = "substituicao"
tipo = "texto"        # opcional: força o tipo
# … parâmetros da técnica
```

| Campo | Técnica | Valores | Padrão |
|---|---|---|---|
| `tecnica` | — | `redacao`, `embaralhamento`, `ruido`, `temperar`, `substituicao`, `cifra_reversivel`, `cifra_irreversivel` | obrigatório |
| `tipo` | todas | `texto`, `inteiro`, `decimal`, `data` | inferido |
| `simbolo` | redação (texto) | um caractere | `"*"` |
| `substituir_por` | redação (número, data) | `fixo`, `nulo` | `fixo` |
| `valor_fixo` | redação (número, data) | valor do tipo da coluna | `0` / `01/01/1900` |
| `percentual` | ruído (números) | ≥ 0 | — |
| `absoluto` | ruído | ≥ 0 (dias em datas) | — |
| `desvio_padrao` | ruído | ≥ 0 (dias em datas) | — |
| `minimo`, `maximo` | ruído (números) | números | sem limite |
| `forma` | temperar | `precisao`, `dispersao`, `peso` | obrigatório |
| `multiplo` | temperar/precisão (números) | > 0 | obrigatório |
| `arredondamento` | temperar/precisão (números) | `proximo`, `abaixo` | `proximo` |
| `truncar` | temperar/precisão (datas) | `mes`, `ano` | obrigatório |
| `fator` | temperar/dispersão e peso | ≥ 0 | obrigatório |
| `substituto` | substituição | `nome`, `cpf`, `cnpj`, `mascara` | obrigatório |
| `mascara` | substituição/máscara | veja [máscaras](#substituto--mascara-identificadores-com-padrão-próprio) | obrigatório |
| `consistente` | substituição, cifragem irreversível | `true`, `false` | `true` |
| `grupo` | substituição, cifragens | texto | ligação padrão |
| `valores_curtos` | cifragem reversível | `cifrar`, `redigir` | `cifrar` |

A pasta `exemplos\` traz receitas prontas para os arquivos fictícios `pacientes.csv` e `exames.csv`:

| Receita | Demonstra |
|---|---|
| `receita-redacao.toml` | Redação de texto, símbolo próprio, data e número (fixo e nulo), tipo forçado |
| `receita-tecnicas.toml` | Embaralhamento, ruído com mínimo, temperar por mês e por faixas |
| `receita-substituicao.toml` | Nomes, CPF ligado entre os dois arquivos, grupo separado para médicos, máscara de matrícula |
| `receita-cifragem.toml` | Cifragem reversível (CPF, matrícula, nome com valores curtos) e irreversível (e-mail) |

---

## Linha de comando

```
pii-veil inspecionar <ARQUIVOS>...
pii-veil executar  -r <RECEITA> [opções] <ARQUIVOS>...
pii-veil reverter  -r <RECEITA> [opções] <ARQUIVOS>...
```

| Opção | Comandos | Descrição |
|---|---|---|
| `-r`, `--receita <ARQUIVO>` | executar, reverter | Receita em TOML (no `reverter`, a receita gravada pelo `executar`) |
| `--pasta-saida <PASTA>` | executar, reverter | Pasta de destino (padrão: a pasta de cada original) |
| `-s`, `--saida <NOME>` | executar, reverter | Nome do arquivo de saída (só com um arquivo de entrada) |
| `--relatorio <ARQUIVO>` | executar, reverter | Caminho do relatório |
| `--sobrescrever` | executar, reverter | Substitui saídas existentes (os originais nunca são sobrescritos) |
| `--senha` | executar | Deriva a chave de uma senha (digitada duas vezes, ou de `PII_VEIL_SENHA`) |
| `--chave` | executar | Usa uma chave existente (digitada, ou de `PII_VEIL_CHAVE`) |

- Sem `--senha` nem `--chave`, se a receita tem cifragem reversível, uma chave nova é gerada e exibida uma única vez no stderr.
- O `reverter` lê na seção `[cifra]` da receita se deve pedir chave ou senha.
- O `reverter` nomeia a saída trocando `_tratado` por `_restaurado`.
- Em caso de erro, a mensagem vai para o stderr e o código de saída é de falha.

---

## Desenvolvimento

O projeto é um workspace Rust em três partes:

```
crates/
├── nucleo/   # pii-veil-nucleo: toda a lógica (formatos, técnicas, cifragem, receita, relatório)
├── cli/      # pii-veil: linha de comando, uma casca fina sobre o núcleo
└── app/      # pii-veil-app: interface gráfica (GPUI / gpui-kit)
docs/
├── decisoes.md   # decisões de projeto D1–D59
└── plano.md      # plano de execução em fases
exemplos/         # dados e receitas fictícios
empacotamento/    # script do pacote portátil
```

A interface pública do núcleo tem quatro operações:
- `inspecionar`: descreve colunas, tipos e suspeitas;
- `executar`: trata e grava;
- `reverter`: recupera a cifragem reversível;
- `simular`: aplica uma técnica a uma amostra em memória, sem gravar nada (é o "antes → depois" da interface).

```powershell
cargo build                      # compila
cargo test --workspace           # roda os testes
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt
cargo run -p pii-veil-cli -- inspecionar exemplos\pacientes.csv
cargo run -p pii-veil-app
```

- **Toolchain:** Rust 1.100.1, fixado em `rust-toolchain.toml`. Todas as dependências estão em versão exata e o `Cargo.lock` é versionado.
- **Testes:** testes de integração pela interface pública do núcleo, com arquivos de verdade, e testes de propriedade (`proptest`). Eles verificam a regra de ouro, a ida e volta da cifragem, que nenhum CPF/CNPJ gerado é válido e que nada vaza para relatórios e erros.
- **Dados:** o `.gitignore` bloqueia arquivos de dados no repositório. Só entram os dados fictícios de `exemplos/` e os arquivos públicos de teste em `crates/nucleo/tests/dados/`.

As decisões de projeto, com o porquê de cada uma, estão em [`docs/decisoes.md`](docs/decisoes.md).

---

## Limitações conhecidas

- **Windows 10:** o app é testado no Windows 11; a validação no Windows 10 está pendente (issue #18). Também não foi verificado o comportamento em máquinas virtuais ou acesso remoto sem aceleração de vídeo.
- **Planilhas:** regravar uma planilha perde formatação visual, gráficos e outros recursos (veja [Formatos](#planilhas)). `.xls`, `.xlsm`, `.xlsb` e `.ods` são sempre gravados como `.xlsx`.
- **Memória:** o arquivo é carregado inteiro em memória. Arquivos de alguns GB exigem uma máquina com memória proporcional.
- **Apagamento de segredos:** a expansão interna da chave AES dentro das bibliotecas `fpe`/`aes`, o campo de digitação de senha e o texto exibido da chave na interface não são apagados da memória pelo pii-veil.
- **Valores curtos cifrados** (menos de 1 milhão de possibilidades) têm proteção fraca. Use `valores_curtos = "redigir"` quando isso não for aceitável.
- **Consistência** preserva a frequência dos valores, o que pode ajudar a reidentificar valores muito frequentes ou muito raros.
- **Mensagens de erro do núcleo** estão só em português. A interface as traduz para o inglês.

---

## Licença

*A definir.* Hoje o projeto não declara licença de código aberto (`license = "UNLICENSED"` no `Cargo.toml`).
