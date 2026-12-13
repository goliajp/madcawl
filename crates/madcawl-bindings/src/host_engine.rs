//! What the engine asks of a document's host: the class of a wrapper,
//! an exception nothing caught, a module import.

use madcawl_dom::{ContentType, NodeKind};
use madcawl_js::{ClassDef, Engine, ErrorKind, Host, HostRef, ModuleRequest, Owned};

use crate::generated::{DocumentClass, DocumentTypeClass};
use crate::host::DomHost;

impl<E: Engine> Host<E> for DomHost<E> {
    fn class_of(&self, obj: HostRef) -> &'static ClassDef<E, Self> {
        if let Some(r) = self.sides.of(obj) {
            return self.sides.get(r).data.class::<E>();
        }
        match self.dom.kind(self.node(obj)) {
            NodeKind::Document if self.dom.content_type(self.node(obj)) == ContentType::Html => &DocumentClass::<E>::DEF,
            // only createDocument makes a document of another type
            NodeKind::Document => &crate::generated::XMLDocumentClass::<E>::DEF,
            NodeKind::Element => crate::elements::class_of::<E>(&self.dom, self.node(obj)),
            NodeKind::Text => &crate::generated::TextClass::<E>::DEF,
            NodeKind::Comment => &crate::generated::CommentClass::<E>::DEF,
            NodeKind::Fragment => &crate::generated::DocumentFragmentClass::<E>::DEF,
            NodeKind::ProcessingInstruction => &crate::generated::ProcessingInstructionClass::<E>::DEF,
            NodeKind::Doctype => &DocumentTypeClass::<E>::DEF,
        }
    }

    fn report_exception(&mut self, e: &mut E, exception: Owned<E::Value>) {
        self.reported += 1;
        match self.workers.current.filter(|w| self.workers.live.contains_key(w)) {
            Some(w) => self.worker_exception(e, w, exception.get()),
            None => self.record_exception(e, exception.get()),
        }
        e.release(exception);
    }

    fn load_imported_module(&mut self, e: &mut E, _: &ModuleRequest<'_>, payload: E::ModulePayload) {
        let err = e.throw_error(ErrorKind::Type, "modules are not supported yet");
        let _sentinel = err.into_raw();
        let ex = e.take_exception().expect("just thrown");
        e.finish_loading_module(self, payload, ex);
    }
}
