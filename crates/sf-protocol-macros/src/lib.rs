use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, LitStr, parse_macro_input};

#[proc_macro_derive(WireShape)]
pub fn derive_wire_shape(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => &fields.named,
            _ => {
                return syn::Error::new_spanned(
                    &input, "WireShape only supports named-field structs",
                )
                .to_compile_error()
                .into();
            }
        },
        _ => {
            return syn::Error::new_spanned(
                &input, "WireShape only supports structs",
            )
            .to_compile_error()
            .into();
        }
    };

    let ids: Vec<_> = fields
        .iter()
        .map(|f| f.ident.as_ref().expect("named field"))
        .collect();
    let tys: Vec<_> = fields.iter().map(|f| &f.ty).collect();
    let field_names: Vec<_> = ids.iter().map(|id| id.to_string()).collect();
    let (impl_generics, ty_generics, where_clause) =
        input.generics.split_for_impl();

    let writes = ids.iter().map(|id| {
        quote! {
            sf_protocol::wire::WireValue::write(&self.#id, __out);
        }
    });
    let len_parts = ids.iter().map(|id| {
        quote! {
            + sf_protocol::wire::WireValue::wire_len(&self.#id)
        }
    });
    let decodes = ids.iter().zip(tys.iter()).map(|(id, ty)| {
        quote! {
            let #id = <#ty as sf_protocol::wire::WireValue>::decode(__cursor)
                .map_err(|e| e.with_field(stringify!(#id)))?;
        }
    });

    let expanded = quote! {
        impl #impl_generics sf_protocol::wire::WireValue for #name #ty_generics #where_clause {
            fn write(&self, __out: &mut sf_protocol::wire::ValueWriter) {
                #(#writes)*
            }

            fn wire_len(&self) -> usize {
                0usize #(#len_parts)*
            }

            fn decode(
                __cursor: &mut sf_protocol::wire::WireCursor<'_>,
            ) -> Result<Self, sf_protocol::wire::WireError> {
                #(#decodes)*
                Ok(Self { #(#ids),* })
            }
        }

        impl #impl_generics #name #ty_generics #where_clause {
            pub const FIELD_NAMES: &'static [&'static str] = &[#(#field_names),*];
        }
    };
    expanded.into()
}

#[proc_macro_derive(WireSection, attributes(wire))]
pub fn derive_wire_section(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let mut key: Option<String> = None;
    for attr in &input.attrs {
        if !attr.path().is_ident("wire") {
            continue;
        }
        let parsed = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("key") {
                let value: LitStr = meta.value()?.parse()?;
                key = Some(value.value());
                Ok(())
            } else {
                Err(meta.error("unknown wire attribute"))
            }
        });
        if let Err(err) = parsed {
            return err.to_compile_error().into();
        }
    }
    let Some(key) = key else {
        return syn::Error::new_spanned(
            &input, "WireSection requires #[wire(key = \"...\")]",
        )
        .to_compile_error()
        .into();
    };
    let (impl_generics, ty_generics, where_clause) =
        input.generics.split_for_impl();
    let expanded = quote! {
        impl #impl_generics sf_protocol::wire::ResponseSection for #name #ty_generics #where_clause {
            fn key(&self) -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed(#key)
            }

            fn write_value(&self, out: &mut sf_protocol::wire::ValueWriter) {
                sf_protocol::wire::WireValue::write(self, out);
            }
        }
    };
    expanded.into()
}
