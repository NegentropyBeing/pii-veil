//! Cifragem que preserva o formato (D4, D5, D17–D19, D35, D37).
//!
//! Cada posição do valor tem uma classe — dígito, maiúscula, minúscula, maiúscula ou
//! minúscula acentuada — e o resto é literal. O valor vira um único número em base mista
//! (o alfabeto de cada posição), cifrado com **FF1** (NIST SP 800-38G, crate `fpe`) em
//! base 2 com *cycle-walking* para ficar dentro do domínio, e volta na mesma forma:
//! dígito continua dígito, maiúscula continua maiúscula, pontuação no lugar (D3).
//!
//! Valores com menos de 1 milhão de possibilidades (D19) não podem usar FF1. Quando a
//! política é "cifrar mesmo assim" (D35), usam uma permutação com chave do domínio —
//! reversível, mas fraca, e isso aparece no relatório.
//!
//! Chaves (D17, D18, D37): uma chave mestra de 256 bits por execução (gerada ou derivada
//! de senha com Argon2id); sub-chave por grupo de colunas ligadas via HMAC-SHA256.
//! Nossas cópias de chaves são apagadas da memória ao sair de escopo (`zeroize`). A
//! expansão interna da chave AES dentro do `fpe`/`aes` não é apagada por essas crates.

use std::collections::HashMap;

use aes::Aes256;
use fpe::ff1::{FF1, FlexibleNumeralString};
use hmac::{Hmac, KeyInit, Mac};
use num_bigint::BigUint;
use rand::Rng;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// Domínio mínimo para cifragem reversível (D19; NIST SP 800-38G Rev. 1, 2º rascunho).
pub(crate) const DOMINIO_MINIMO: u32 = 1_000_000;

const MAIUSCULAS_ACENTUADAS: [char; 13] = [
    'Á', 'À', 'Â', 'Ã', 'É', 'Ê', 'Í', 'Ó', 'Ô', 'Õ', 'Ú', 'Ü', 'Ç',
];
const MINUSCULAS_ACENTUADAS: [char; 13] = [
    'á', 'à', 'â', 'ã', 'é', 'ê', 'í', 'ó', 'ô', 'õ', 'ú', 'ü', 'ç',
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Classe {
    Digito,
    /// Primeiro dígito de uma coluna inteira, quando não é zero (não criar zero à
    /// esquerda, o que mudaria o tipo — D3).
    DigitoNaoZero,
    Maiuscula,
    Minuscula,
    MaiusculaAcentuada,
    MinusculaAcentuada,
}

impl Classe {
    fn base(self) -> u32 {
        match self {
            Classe::Digito => 10,
            Classe::DigitoNaoZero => 9,
            Classe::Maiuscula | Classe::Minuscula => 26,
            Classe::MaiusculaAcentuada | Classe::MinusculaAcentuada => 13,
        }
    }

    fn codigo(self) -> char {
        match self {
            Classe::Digito => 'd',
            Classe::DigitoNaoZero => 'n',
            Classe::Maiuscula => 'U',
            Classe::Minuscula => 'u',
            Classe::MaiusculaAcentuada => 'V',
            Classe::MinusculaAcentuada => 'v',
        }
    }

    fn indice(self, c: char) -> u32 {
        match self {
            Classe::Digito => c as u32 - '0' as u32,
            Classe::DigitoNaoZero => c as u32 - '1' as u32,
            Classe::Maiuscula => c as u32 - 'A' as u32,
            Classe::Minuscula => c as u32 - 'a' as u32,
            Classe::MaiusculaAcentuada => {
                MAIUSCULAS_ACENTUADAS.iter().position(|x| *x == c).unwrap() as u32
            }
            Classe::MinusculaAcentuada => {
                MINUSCULAS_ACENTUADAS.iter().position(|x| *x == c).unwrap() as u32
            }
        }
    }

    fn simbolo(self, i: u32) -> char {
        match self {
            Classe::Digito => char::from(b'0' + i as u8),
            Classe::DigitoNaoZero => char::from(b'1' + i as u8),
            Classe::Maiuscula => char::from(b'A' + i as u8),
            Classe::Minuscula => char::from(b'a' + i as u8),
            Classe::MaiusculaAcentuada => MAIUSCULAS_ACENTUADAS[i as usize],
            Classe::MinusculaAcentuada => MINUSCULAS_ACENTUADAS[i as usize],
        }
    }
}

fn classificar(c: char, primeiro_digito: bool, inteiro: bool) -> Option<Classe> {
    if c.is_ascii_digit() {
        Some(if primeiro_digito && inteiro && c != '0' {
            Classe::DigitoNaoZero
        } else {
            Classe::Digito
        })
    } else if c.is_ascii_uppercase() {
        Some(Classe::Maiuscula)
    } else if c.is_ascii_lowercase() {
        Some(Classe::Minuscula)
    } else if MAIUSCULAS_ACENTUADAS.contains(&c) {
        Some(Classe::MaiusculaAcentuada)
    } else if MINUSCULAS_ACENTUADAS.contains(&c) {
        Some(Classe::MinusculaAcentuada)
    } else {
        None
    }
}

/// A forma de um valor: para cada posição, a classe e o índice no alfabeto, ou um literal.
struct Forma(Vec<Result<(Classe, u32), char>>);

impl Forma {
    fn de(valor: &str, inteiro: bool) -> Forma {
        let mut posicoes = Vec::with_capacity(valor.len());
        let mut antes_do_primeiro_digito = true;
        for (i, c) in valor.chars().enumerate() {
            let sinal = i == 0 && (c == '-' || c == '+');
            let primeiro = antes_do_primeiro_digito && c.is_ascii_digit();
            if !sinal {
                antes_do_primeiro_digito = false;
            }
            posicoes.push(match classificar(c, primeiro, inteiro) {
                Some(classe) => Ok((classe, classe.indice(c))),
                None => Err(c),
            });
        }
        Forma(posicoes)
    }

    fn variavel(&self) -> bool {
        self.0.iter().any(Result::is_ok)
    }

    fn dominio(&self) -> BigUint {
        self.0
            .iter()
            .filter_map(|p| p.as_ref().ok())
            .fold(BigUint::from(1u32), |n, (c, _)| n * c.base())
    }

    fn indice(&self) -> BigUint {
        self.0
            .iter()
            .filter_map(|p| p.as_ref().ok())
            .fold(BigUint::from(0u32), |n, (c, i)| n * c.base() + *i)
    }

    /// O valor com as posições variáveis trocadas pelos dígitos de `indice` (base mista).
    fn com_indice(&self, mut indice: BigUint) -> String {
        let mut simbolos = vec![' '; self.0.len()];
        for (k, p) in self.0.iter().enumerate().rev() {
            simbolos[k] = match p {
                Ok((classe, _)) => {
                    let base = BigUint::from(classe.base());
                    let resto = (&indice % &base)
                        .to_u32_digits()
                        .first()
                        .copied()
                        .unwrap_or(0);
                    indice /= base;
                    classe.simbolo(resto)
                }
                Err(literal) => *literal,
            };
        }
        simbolos.into_iter().collect()
    }

    /// Ajuste (*tweak*) do FF1: grupo + o padrão de classes e literais. Valores com
    /// formas diferentes ficam em domínios separados.
    fn ajuste(&self, grupo: &str) -> Vec<u8> {
        let mut t = format!("pii-veil/v1|{grupo}|");
        for p in &self.0 {
            match p {
                Ok((classe, _)) => t.push(classe.codigo()),
                Err(literal) => {
                    t.push('\\');
                    t.push(*literal);
                }
            }
        }
        t.into_bytes()
    }
}

/// O valor tem menos possibilidades que o domínio mínimo (D19)? Valores sem nenhuma
/// posição variável (só pontuação) não contam como curtos: não há o que cifrar.
pub(crate) fn curto(valor: &str, inteiro: bool) -> bool {
    let forma = Forma::de(valor, inteiro);
    forma.variavel() && forma.dominio() < BigUint::from(DOMINIO_MINIMO)
}

/// Troca cada posição variável por um símbolo sorteado da mesma classe (cifragem
/// irreversível sem consistência: cada ocorrência é independente).
pub(crate) fn aleatorio(valor: &str, inteiro: bool, rng: &mut impl rand::RngExt) -> String {
    Forma::de(valor, inteiro)
        .0
        .iter()
        .map(|p| match p {
            Ok((classe, _)) => classe.simbolo(rng.random_range(0..classe.base())),
            Err(literal) => *literal,
        })
        .collect()
}

// ------------------------------------------------------------------ chaves

type HmacSha256 = Hmac<Sha256>;

/// Chave mestra de 256 bits. Apagada da memória quando sai de escopo.
pub(crate) struct Mestra(Zeroizing<[u8; 32]>);

fn prf(chave: &[u8], mensagem: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut mac =
        <HmacSha256 as KeyInit>::new_from_slice(chave).expect("HMAC aceita qualquer chave");
    mac.update(mensagem);
    let mut saida = Zeroizing::new([0u8; 32]);
    saida.copy_from_slice(&mac.finalize().into_bytes());
    saida
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

fn de_hex(texto: &str) -> Option<Vec<u8>> {
    if !texto.len().is_multiple_of(2) {
        return None;
    }
    (0..texto.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(texto.get(i..i + 2)?, 16).ok())
        .collect()
}

pub(crate) fn sal_hex(sal: &[u8]) -> String {
    hex(sal)
}

pub(crate) fn sal_de_hex(texto: &str) -> Option<Vec<u8>> {
    de_hex(texto)
}

/// Parâmetros do Argon2id (D17): 64 MiB, 3 passadas, 1 via.
pub(crate) const ARGON2_MEMORIA_KIB: u32 = 64 * 1024;
pub(crate) const ARGON2_ITERACOES: u32 = 3;
pub(crate) const ARGON2_PARALELISMO: u32 = 1;

impl Mestra {
    pub(crate) fn aleatoria(rng: &mut impl Rng) -> Mestra {
        let mut chave = Zeroizing::new([0u8; 32]);
        rng.fill_bytes(chave.as_mut());
        Mestra(chave)
    }

    /// Texto da chave para o usuário guardar: 64 dígitos hexadecimais em grupos de 8.
    pub(crate) fn texto(&self) -> Zeroizing<String> {
        let h = Zeroizing::new(hex(self.0.as_ref()));
        Zeroizing::new(
            h.as_bytes()
                .chunks(8)
                .map(|c| std::str::from_utf8(c).unwrap())
                .collect::<Vec<_>>()
                .join("-"),
        )
    }

    /// Lê a chave digitada (com ou sem hífens e espaços, maiúsculas ou minúsculas).
    pub(crate) fn de_texto(texto: &str) -> Option<Mestra> {
        let limpo: Zeroizing<String> = Zeroizing::new(
            texto
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '-')
                .collect(),
        );
        let bytes = Zeroizing::new(de_hex(&limpo)?);
        let arr: [u8; 32] = bytes.as_slice().try_into().ok()?;
        Some(Mestra(Zeroizing::new(arr)))
    }

    pub(crate) fn de_senha(senha: &str, sal: &[u8], m: u32, t: u32, p: u32) -> Option<Mestra> {
        let parametros = argon2::Params::new(m, t, p, Some(32)).ok()?;
        let argon = argon2::Argon2::new(
            argon2::Algorithm::Argon2id,
            argon2::Version::V0x13,
            parametros,
        );
        let mut chave = Zeroizing::new([0u8; 32]);
        argon
            .hash_password_into(senha.as_bytes(), sal, chave.as_mut())
            .ok()?;
        Some(Mestra(chave))
    }

    /// Verificador da chave (gravado na receita): permite recusar chave ou senha errada
    /// sem guardar a chave. Não revela a chave.
    pub(crate) fn verificador(&self) -> String {
        hex(&prf(self.0.as_ref(), b"pii-veil/v1/verificador")[..16])
    }
}

// ------------------------------------------------------------------ cifrador

/// Cifra e decifra valores de um grupo de colunas ligadas (D37).
pub(crate) struct Cifrador {
    ff1: FF1<Aes256>,
    chave_curtos: Zeroizing<[u8; 32]>,
    grupo: String,
    /// Permutações dos domínios pequenos, por ajuste: (direta, inversa).
    permutacoes: HashMap<Vec<u8>, (Vec<u32>, Vec<u32>)>,
}

impl Cifrador {
    pub(crate) fn new(mestra: &Mestra, grupo: &str) -> Cifrador {
        let subchave = prf(
            mestra.0.as_ref(),
            format!("pii-veil/v1/subchave|{grupo}").as_bytes(),
        );
        let ff1 = FF1::<Aes256>::new(subchave.as_ref(), 2).expect("base 2 é válida");
        Cifrador {
            ff1,
            chave_curtos: prf(subchave.as_ref(), b"pii-veil/v1/curtos"),
            grupo: grupo.to_string(),
            permutacoes: HashMap::new(),
        }
    }

    pub(crate) fn cifrar(&mut self, valor: &str, inteiro: bool) -> String {
        self.aplicar(valor, inteiro, true)
    }

    pub(crate) fn decifrar(&mut self, valor: &str, inteiro: bool) -> String {
        self.aplicar(valor, inteiro, false)
    }

    fn aplicar(&mut self, valor: &str, inteiro: bool, cifrar: bool) -> String {
        let forma = Forma::de(valor, inteiro);
        if !forma.variavel() {
            return valor.to_string();
        }
        let n = forma.dominio();
        let x = forma.indice();
        let ajuste = forma.ajuste(&self.grupo);
        let y = if n < BigUint::from(DOMINIO_MINIMO) {
            let n = n.to_u32_digits().first().copied().unwrap_or(1);
            let chave = self.chave_curtos.as_ref();
            let (direta, inversa) = self
                .permutacoes
                .entry(ajuste.clone())
                .or_insert_with(|| permutacao(chave, &ajuste, n));
            let i = x.to_u32_digits().first().copied().unwrap_or(0) as usize;
            BigUint::from(if cifrar { direta[i] } else { inversa[i] })
        } else {
            self.ff1_no_dominio(&ajuste, x, &n, cifrar)
        };
        forma.com_indice(y)
    }

    /// FF1 em base 2 sobre o menor número de bits que cobre o domínio, repetindo até o
    /// resultado cair dentro dele (*cycle-walking*; em média menos de 2 vezes).
    fn ff1_no_dominio(&self, ajuste: &[u8], x: BigUint, n: &BigUint, cifrar: bool) -> BigUint {
        let bits = (n - 1u32).bits().max(20);
        let mut z = x;
        loop {
            let entrada = FlexibleNumeralString::from(para_bits(&z, bits));
            let saida = if cifrar {
                self.ff1.encrypt(ajuste, &entrada)
            } else {
                self.ff1.decrypt(ajuste, &entrada)
            }
            .expect("comprimento e base válidos");
            z = de_bits(&Vec::<u16>::from(saida));
            if &z < n {
                return z;
            }
        }
    }
}

fn para_bits(x: &BigUint, bits: u64) -> Vec<u16> {
    (0..bits).rev().map(|i| u16::from(x.bit(i))).collect()
}

fn de_bits(bits: &[u16]) -> BigUint {
    bits.iter()
        .fold(BigUint::from(0u32), |n, b| (n << 1u32) + u32::from(*b))
}

/// Permutação com chave de `0..n` (Fisher–Yates com fluxo SHA-256 em modo contador).
/// Determinística e estável entre versões: não depende de geradores de bibliotecas.
fn permutacao(chave: &[u8], ajuste: &[u8], n: u32) -> (Vec<u32>, Vec<u32>) {
    let semente = prf(chave, ajuste);
    let mut contador: u64 = 0;
    let mut bloco: Vec<u64> = Vec::new();
    let mut proximo = || {
        if bloco.is_empty() {
            let mut h = Sha256::new();
            h.update(semente.as_ref());
            h.update(contador.to_le_bytes());
            contador += 1;
            let d = h.finalize();
            bloco = d
                .chunks(8)
                .map(|c| u64::from_le_bytes(c.try_into().unwrap()))
                .collect();
        }
        bloco.pop().unwrap()
    };
    let mut direta: Vec<u32> = (0..n).collect();
    for i in (1..n as usize).rev() {
        let j = (proximo() % (i as u64 + 1)) as usize;
        direta.swap(i, j);
    }
    let mut inversa = vec![0u32; n as usize];
    for (i, &v) in direta.iter().enumerate() {
        inversa[v as usize] = i as u32;
    }
    (direta, inversa)
}

#[cfg(test)]
mod testes {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;

    #[test]
    fn ida_e_volta_e_forma_preservada() {
        let mestra = Mestra::aleatoria(&mut StdRng::seed_from_u64(1));
        let mut c = Cifrador::new(&mestra, "g");
        for (v, inteiro) in [
            ("123.456.789-09", false),
            ("4829173K", false),
            ("Maria da Silva Souza", false),
            ("JOÃO PEREIRA", false),
            ("ana", false),
            ("x", false),
            ("98765432100", true),
            ("-1234567", true),
            ("...", false),
        ] {
            let cifrado = c.cifrar(v, inteiro);
            assert_eq!(c.decifrar(&cifrado, inteiro), v, "{v}");
            assert_eq!(v.chars().count(), cifrado.chars().count());
            for (a, b) in v.chars().zip(cifrado.chars()) {
                assert_eq!(
                    classificar(a, false, false)
                        .map(Classe::codigo)
                        .map(|c| c.to_ascii_lowercase()),
                    classificar(b, false, false)
                        .map(Classe::codigo)
                        .map(|c| c.to_ascii_lowercase()),
                    "{v} → {cifrado}"
                );
            }
            if inteiro {
                assert!(!cifrado.trim_start_matches(['-', '+']).starts_with('0'));
            }
        }
    }

    #[test]
    fn chave_em_texto_ida_e_volta() {
        let mestra = Mestra::aleatoria(&mut StdRng::seed_from_u64(2));
        let texto = mestra.texto();
        assert_eq!(texto.len(), 64 + 7);
        let lida = Mestra::de_texto(&texto.to_lowercase().replace('-', " ")).unwrap();
        assert_eq!(lida.verificador(), mestra.verificador());
        assert!(Mestra::de_texto("abc").is_none());
    }

    #[test]
    fn permutacao_e_bijecao() {
        let (d, i) = permutacao(b"k", b"t", 1000);
        let mut ordenada = d.clone();
        ordenada.sort_unstable();
        assert_eq!(ordenada, (0..1000).collect::<Vec<_>>());
        assert!(
            d.iter()
                .enumerate()
                .all(|(k, &v)| i[v as usize] == k as u32)
        );
    }
}
