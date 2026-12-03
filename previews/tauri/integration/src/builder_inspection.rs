use std::collections::HashSet;
use syn::{Expr, Pat, Stmt, visit::Visit};

fn path_is(expr: &Expr, segments: &[&str]) -> bool {
    let Expr::Path(path) = expr else { return false };
    path.qself.is_none()
        && path.path.segments.len() == segments.len()
        && path
            .path
            .segments
            .iter()
            .zip(segments)
            .all(|(a, b)| a.ident == *b)
}

fn standard_builder(expr: &Expr, bindings: &HashSet<String>) -> bool {
    match expr {
        Expr::Call(call) => {
            call.args.is_empty() && path_is(&call.func, &["tauri", "Builder", "default"])
        }
        Expr::Path(path) => path
            .path
            .get_ident()
            .is_some_and(|id| bindings.contains(&id.to_string())),
        Expr::MethodCall(call) => {
            call.method == "plugin" && standard_builder(&call.receiver, bindings)
        }
        Expr::Paren(paren) => standard_builder(&paren.expr, bindings),
        _ => false,
    }
}

#[derive(Default)]
struct Inspection {
    bindings: HashSet<String>,
    calls: usize,
    supported: usize,
}

impl<'ast> Visit<'ast> for Inspection {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        let outer = std::mem::take(&mut self.bindings);
        self.visit_block(&item.block);
        self.bindings = outer;
    }

    fn visit_block(&mut self, block: &'ast syn::Block) {
        let outer = self.bindings.clone();
        for stmt in &block.stmts {
            if let Stmt::Local(local) = stmt {
                if let Some(init) = &local.init {
                    self.visit_expr(&init.expr);
                }
                if let Pat::Ident(pat) = &local.pat {
                    let supported = pat.mutability.is_none()
                        && pat.by_ref.is_none()
                        && local
                            .init
                            .as_ref()
                            .is_some_and(|init| standard_builder(&init.expr, &self.bindings));
                    self.bindings.remove(&pat.ident.to_string());
                    if supported {
                        self.bindings.insert(pat.ident.to_string());
                    }
                }
            } else {
                self.visit_stmt(stmt);
            }
        }
        self.bindings = outer;
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if path_is(&call.func, &["sdable_preview", "configure"]) {
            self.calls += 1;
            if call.args.len() == 1 && standard_builder(&call.args[0], &self.bindings) {
                self.supported += 1;
            }
        }
        syn::visit::visit_expr_call(self, call);
    }
}

pub(super) fn is_managed(entry: &str, modules: &[String]) -> bool {
    let Ok(file) = syn::parse_file(entry) else {
        return false;
    };
    if !file.items.iter().any(|item| matches!(item, syn::Item::Mod(module) if module.ident == "sdable_preview" && module.content.is_none())) {
        return false;
    }
    let mut inspection = Inspection::default();
    inspection.visit_file(&file);
    for source in modules {
        let Ok(file) = syn::parse_file(source) else {
            return false;
        };
        inspection.visit_file(&file);
    }
    inspection.calls == 1 && inspection.supported == 1
}

#[cfg(test)]
mod tests;
