use std::{collections::BTreeSet, fs, io};
use syn::{
    Attribute, Expr, ItemExternCrate, ItemMod, ItemUse, Lit, LitStr, Macro, Path, UseTree,
    visit::{self, Visit},
};

#[derive(Default)]
struct Imports {
    paths: BTreeSet<String>,
    files: BTreeSet<String>,
    platform_cfg: bool,
}

fn identifier(value: &syn::Ident) -> String {
    value.to_string().trim_start_matches("r#").to_owned()
}

fn test_only(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("cfg")
            && attr
                .parse_args::<syn::Ident>()
                .is_ok_and(|name| name == "test")
    })
}

fn platform_condition(meta: &syn::Meta) -> bool {
    if let syn::Meta::List(list) = meta {
        return list
            .parse_args_with(
                syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            )
            .is_ok_and(|items| items.iter().any(platform_condition));
    }
    ["unix", "windows", "target_os", "target_family"]
        .iter()
        .any(|name| meta.path().is_ident(name))
}

impl Imports {
    fn collect(&mut self, prefix: &str, tree: &UseTree) {
        let name = match tree {
            UseTree::Path(path) => {
                return self.collect(
                    &format!("{prefix}{}::", identifier(&path.ident)),
                    &path.tree,
                );
            }
            UseTree::Name(name) => identifier(&name.ident),
            UseTree::Rename(rename) => identifier(&rename.ident),
            UseTree::Glob(_) => "*".into(),
            UseTree::Group(group) => {
                for item in &group.items {
                    self.collect(prefix, item);
                }
                return;
            }
        };
        self.paths.insert(format!("{prefix}{name}"));
    }
}

type Arguments = syn::punctuated::Punctuated<Expr, syn::Token![,]>;

// Resolve only literal paths and the owning package's manifest directory.
// Never evaluate a macro or read the checker's process environment.
fn include_path(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(value) => match &value.lit {
            Lit::Str(path) => Some(path.value()),
            _ => None,
        },
        Expr::Macro(call) if call.mac.path.is_ident("concat") => call
            .mac
            .parse_body_with(Arguments::parse_terminated)
            .ok()?
            .iter()
            .map(include_path)
            .collect(),
        Expr::Macro(call)
            if call.mac.path.is_ident("env")
                && call.mac.parse_body::<LitStr>().ok()?.value() == "CARGO_MANIFEST_DIR" =>
        {
            Some("$CARGO_MANIFEST_DIR".into())
        }
        _ => None,
    }
}

impl<'ast> Visit<'ast> for Imports {
    fn visit_item_mod(&mut self, item: &ItemMod) {
        if test_only(&item.attrs) {
            return;
        }
        visit::visit_item_mod(self, item);
    }

    fn visit_item_use(&mut self, item: &ItemUse) {
        for attr in &item.attrs {
            self.visit_attribute(attr);
        }
        self.collect("", &item.tree);
    }

    fn visit_item_extern_crate(&mut self, item: &ItemExternCrate) {
        for attr in &item.attrs {
            self.visit_attribute(attr);
        }
        self.paths.insert(identifier(&item.ident));
    }

    fn visit_path(&mut self, path: &Path) {
        if path.segments.len() > 1 {
            self.paths.insert(
                path.segments
                    .iter()
                    .map(|s| identifier(&s.ident))
                    .collect::<Vec<_>>()
                    .join("::"),
            );
        }
        visit::visit_path(self, path);
    }

    fn visit_attribute(&mut self, attr: &Attribute) {
        if attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr") {
            self.platform_cfg |= platform_condition(&attr.meta);
        }
        if attr.path().is_ident("path")
            && let syn::Meta::NameValue(meta) = &attr.meta
            && let Expr::Lit(expr) = &meta.value
            && let Lit::Str(file) = &expr.lit
        {
            self.files.insert(file.value());
        }
    }

    fn visit_macro(&mut self, mac: &Macro) {
        if mac.path.is_ident("cfg") {
            self.platform_cfg |= mac
                .parse_body::<syn::Meta>()
                .is_ok_and(|meta| platform_condition(&meta));
        }
        if mac.path.segments.last().is_some_and(|s| {
            matches!(
                s.ident.to_string().as_str(),
                "include" | "include_bytes" | "include_str"
            )
        }) && let Ok(args) = mac.parse_body_with(Arguments::parse_terminated)
            && let Some(file) = args.first().and_then(include_path)
        {
            self.files.insert(file);
        }
        if mac
            .path
            .segments
            .last()
            .is_some_and(|s| s.ident == "command_error_scope")
            && let Ok(args) = mac.parse_body_with(Arguments::parse_terminated)
        {
            for arg in &args {
                self.visit_expr(arg);
            }
        }
        visit::visit_macro(self, mac);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let files: Vec<String> = serde_json::from_reader(io::stdin())?;
    for file in files {
        let source = fs::read_to_string(&file).map_err(|error| format!("{file}: {error}"))?;
        let syntax = syn::parse_file(&source).map_err(|error| format!("{file}: {error}"))?;
        if test_only(&syntax.attrs) {
            continue;
        }
        let mut imports = Imports::default();
        imports.visit_file(&syntax);
        let modules: Vec<_> = syntax
            .items
            .iter()
            .filter_map(|item| match item {
                syn::Item::Mod(item) if !test_only(&item.attrs) => Some(identifier(&item.ident)),
                _ => None,
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string(&(
                file,
                imports.paths,
                imports.files,
                modules,
                imports.platform_cfg
            ))?
        );
    }
    Ok(())
}
