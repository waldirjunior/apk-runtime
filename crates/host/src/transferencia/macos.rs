// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O pedido HTTP pela `NSURLSession`, numa sessão que não guarda nada e que só dura o pedido.
//!
//! As respostas chegam numa thread da sessão, que as passa por uma fila curta para a de quem chamou. Com
//! a fila cheia, a sessão espera, e o que ainda não foi lido não se junta na memória.

use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};

use block2::DynBlock;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::{
    NSData, NSError, NSHTTPCookieAcceptPolicy, NSHTTPURLResponse, NSMutableURLRequest, NSObject,
    NSString, NSURL, NSURLRequest, NSURLRequestCachePolicy, NSURLResponse, NSURLSession,
    NSURLSessionConfiguration, NSURLSessionDataDelegate, NSURLSessionDataTask,
    NSURLSessionDelegate, NSURLSessionResponseDisposition, NSURLSessionTask,
    NSURLSessionTaskDelegate,
};

use super::{CONFERENCIA, FIXOS, PARADA, Pedido, Receber, Resposta};

/// Quantos avisos da sessão esperam por quem os lê.
const FILA: usize = 16;

enum Aviso {
    Resposta(Resposta),
    Dados(Vec<u8>),
    /// O fim, com o motivo se não foi o esperado.
    Fim(Option<String>),
}

define_class!(
    // SAFETY: NSObject não tem exigência para subclasse, e o delegado não implementa Drop.
    #[unsafe(super(NSObject))]
    #[name = "APKRuntimeTransferencia"]
    #[ivars = SyncSender<Aviso>]
    struct Delegado;

    // SAFETY: o protocolo não tem exigência além dos métodos do NSObject.
    unsafe impl NSObjectProtocol for Delegado {}

    // SAFETY: nenhum método obrigatório.
    unsafe impl NSURLSessionDelegate for Delegado {}

    // SAFETY: as assinaturas são as do protocolo.
    unsafe impl NSURLSessionTaskDelegate for Delegado {
        #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
        fn redirecionada(
            &self,
            _sessao: &NSURLSession,
            _tarefa: &NSURLSessionTask,
            _resposta: &NSHTTPURLResponse,
            _pedido: &NSURLRequest,
            responder: &DynBlock<dyn Fn(*mut NSURLRequest)>,
        ) {
            // Sem outro pedido, a sessão entrega o 3xx como a resposta.
            responder.call((std::ptr::null_mut(),));
        }

        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn terminada(
            &self,
            _sessao: &NSURLSession,
            _tarefa: &NSURLSessionTask,
            erro: Option<&NSError>,
        ) {
            self.avisar(Aviso::Fim(erro.map(descrever)));
        }
    }

    // SAFETY: as assinaturas são as do protocolo.
    unsafe impl NSURLSessionDataDelegate for Delegado {
        #[unsafe(method(URLSession:dataTask:didReceiveResponse:completionHandler:))]
        fn respondida(
            &self,
            _sessao: &NSURLSession,
            _tarefa: &NSURLSessionDataTask,
            resposta: &NSURLResponse,
            responder: &DynBlock<dyn Fn(NSURLSessionResponseDisposition)>,
        ) {
            if let Some(resposta) = resposta.downcast_ref::<NSHTTPURLResponse>() {
                self.avisar(Aviso::Resposta(ler(resposta)));
            }
            responder.call((NSURLSessionResponseDisposition::Allow,));
        }

        #[unsafe(method(URLSession:dataTask:didReceiveData:))]
        fn recebida(
            &self,
            _sessao: &NSURLSession,
            _tarefa: &NSURLSessionDataTask,
            dados: &NSData,
        ) {
            self.avisar(Aviso::Dados(dados.to_vec()));
        }
    }
);

impl Delegado {
    fn novo(avisos: SyncSender<Aviso>) -> Retained<Delegado> {
        let novo = Delegado::alloc().set_ivars(avisos);
        // SAFETY: init de NSObject.
        unsafe { msg_send![super(novo), init] }
    }

    fn avisar(&self, aviso: Aviso) {
        // Quem chamou já desistiu, e a sessão está sendo encerrada.
        let _ = self.ivars().send(aviso);
    }
}

pub fn pedir(pedido: &Pedido, receber: &mut Receber) -> Result<Resposta, String> {
    autoreleasepool(|_| {
        let endereco = NSURL::URLWithString(&NSString::from_str(pedido.endereco))
            .ok_or_else(|| format!("endereço inválido: {}", pedido.endereco))?;
        let montado = NSMutableURLRequest::requestWithURL(&endereco);
        for (nome, valor) in FIXOS.iter().chain(pedido.cabecalhos) {
            montado.setValue_forHTTPHeaderField(
                Some(&NSString::from_str(valor)),
                &NSString::from_str(nome),
            );
        }
        let (avisos, recebidos) = sync_channel(FILA);
        let delegado = Delegado::novo(avisos);
        // SAFETY: o delegado implementa os protocolos, e sem fila a sessão cria uma, serial.
        let sessao = unsafe {
            NSURLSession::sessionWithConfiguration_delegate_delegateQueue(
                &configuracao(pedido),
                Some(ProtocolObject::from_ref(&*delegado)),
                None,
            )
        };
        sessao.dataTaskWithRequest(&montado).resume();
        let resposta = acompanhar(pedido, recebidos, receber);
        // A sessão só solta o delegado quando é encerrada.
        sessao.invalidateAndCancel();
        resposta
    })
}

fn configuracao(pedido: &Pedido) -> Retained<NSURLSessionConfiguration> {
    let configuracao = NSURLSessionConfiguration::ephemeralSessionConfiguration();
    configuracao.setHTTPShouldSetCookies(false);
    configuracao.setHTTPCookieAcceptPolicy(NSHTTPCookieAcceptPolicy::Never);
    configuracao.setHTTPCookieStorage(None);
    configuracao.setURLCache(None);
    configuracao.setURLCredentialStorage(None);
    configuracao.setRequestCachePolicy(NSURLRequestCachePolicy::ReloadIgnoringLocalCacheData);
    configuracao.setTimeoutIntervalForRequest(PARADA.as_secs_f64());
    configuracao.setTimeoutIntervalForResource(pedido.prazo.as_secs_f64());
    configuracao
}

/// Entrega o que chega até o fim do pedido. Ao voltar, a fila some, e a thread da sessão que esperava
/// lugar nela segue.
fn acompanhar(
    pedido: &Pedido,
    recebidos: Receiver<Aviso>,
    receber: &mut Receber,
) -> Result<Resposta, String> {
    let mut resposta = None;
    loop {
        if (pedido.cancelado)() {
            return Err("cancelado".into());
        }
        match recebidos.recv_timeout(CONFERENCIA) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Aviso::Resposta(nova)) => resposta = Some(nova),
            Ok(Aviso::Dados(dados)) => {
                let resposta = resposta.as_ref().ok_or("dados antes da resposta")?;
                receber(resposta, &dados)?;
            }
            Ok(Aviso::Fim(None)) => return resposta.ok_or_else(|| "sem resposta HTTP".into()),
            Ok(Aviso::Fim(Some(motivo))) => return Err(motivo),
            Err(RecvTimeoutError::Disconnected) => return Err("a sessão terminou sem aviso".into()),
        }
    }
}

fn ler(resposta: &NSHTTPURLResponse) -> Resposta {
    let mut cabecalhos = Vec::new();
    let (nomes, valores) = resposta.allHeaderFields().to_vecs();
    for (nome, valor) in nomes.iter().zip(&valores) {
        if let (Some(nome), Some(valor)) = (
            nome.downcast_ref::<NSString>(),
            valor.downcast_ref::<NSString>(),
        ) {
            cabecalhos.push((nome.to_string(), valor.to_string()));
        }
    }
    Resposta {
        estado: u16::try_from(resposta.statusCode()).unwrap_or(0),
        cabecalhos,
    }
}

/// O motivo no idioma do usuário, com o número, que é o que se procura na documentação.
fn descrever(erro: &NSError) -> String {
    format!("{} ({})", erro.localizedDescription(), erro.code())
}
