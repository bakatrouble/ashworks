//! The `allowDomain` / `preloadedRSLs` security wrappers
//! (`codegenModuleFactorySecurityWrapper` port), built as
//! genco-as3 tokens (FLEX-231).

use genco::quote;
use genco_as3::helpers::{
    CommentItem, ForInItem, FunctionItem, IfItem, IfStatementItem, Parameter, ReturnItem,
    VariableItem,
};

use super::super::genco_render::{Tokens, blank_line, doc_comment, line, quoted, raw, seq};

/// The `allowDomain` / `preloadedRSLs` security wrappers (mirrors
/// `codegenModuleFactorySecurityWrapper`, application flavor).
pub(super) fn security_wrappers() -> Tokens {
    let mut members = Tokens::new();
    line(&mut members, doc_comment(&["@private"]));
    let mut preloaded_var =
        VariableItem::tokens("private", false, "_preloadedRSLs", Some("Dictionary"), None);
    preloaded_var.append(raw(" // key: LoaderInfo, value: Vector.<RSLData>"));
    line(&mut members, preloaded_var);
    blank_line(&mut members, doc_comment(&["@private"]));
    line(
        &mut members,
        VariableItem::tokens(
            "private",
            false,
            "_allowDomainParameters",
            Some("Vector.<Array>"),
            None,
        ),
    );
    blank_line(&mut members, doc_comment(&["@private"]));
    line(
        &mut members,
        VariableItem::tokens(
            "private",
            false,
            "_allowInsecureDomainParameters",
            Some("Vector.<Array>"),
            None,
        ),
    );
    blank_line(
        &mut members,
        doc_comment(&[
            "@private",
            "The RSLs loaded by this system manager before the application",
            "starts. RSLs loaded by the application are not included in this list.",
        ]),
    );
    line(
        &mut members,
        FunctionItem::getter_tokens(
            "override public",
            "preloadedRSLs",
            Some("Dictionary"),
            &seq(&[
                IfStatementItem::tokens(
                    &quote!(_preloadedRSLs == null),
                    &quote!(_preloadedRSLs = new Dictionary(true);),
                    None,
                ),
                ReturnItem::tokens(Some(&quote!(_preloadedRSLs))),
            ]),
        ),
    );
    for method in ["allowDomain", "allowInsecureDomain"] {
        blank_line(&mut members, allow_domain_member(method));
    }
    blank_line(&mut members, doc_comment(&["@private"]));
    line(
        &mut members,
        FunctionItem::tokens(
            "private",
            "addPreloadedRSLHandler",
            &[Parameter {
                name: "event",
                ty: Some("RSLEvent"),
                default: None,
            }],
            Some("void"),
            &add_preloaded_handler_body(),
        ),
    );
    members
}

/// One `allowDomain`/`allowInsecureDomain` wrapper
/// (`codegenModuleFactorySecurityWrapper` per-method arm).
fn allow_domain_member(method: &str) -> Tokens {
    let prop = format!("{method}InRSL");
    let prop_token = quoted(&prop);
    let cap = if method == "allowDomain" {
        "_allowDomainParameters"
    } else {
        "_allowInsecureDomainParameters"
    };
    let mut comment = Tokens::new();
    comment.append(raw("/**\n     *  @private\n     *  Calls Security."));
    comment.append(raw(method));
    comment.append(raw(
        "() for the SWF associated with this IFlexModuleFactory\n     *  plus all the SWFs assocatiated with RSLs preLoaded by this IFlexModuleFactory.\n     *\n     */",
    ));
    let body = seq(&[
        quote!(Security.$method.apply(null, domains);),
        ForInItem::tokens(
            &quote!(var loaderInfo:Object),
            &quote!(_preloadedRSLs),
            false,
            &IfStatementItem::tokens(
                &quote!(loaderInfo.content && ($(&prop_token) in loaderInfo.content)),
                &quote!(loaderInfo.content[$prop_token].apply(null, domains);),
                None,
            ),
        ),
        IfStatementItem::tokens(&quote!(!$cap), &quote!($cap = new Vector.<Array>();), None),
        quote!($cap.push(domains);),
        CommentItem::tokens(
            "Run our handler before the default handlers so the RSL is trusted before the\ndefault handlers run.",
        ),
        quote!(addEventListener(RSLEvent.RSL_ADD_PRELOADED, addPreloadedRSLHandler, false, 50);),
    ]);
    let mut tokens = comment;
    line(
        &mut tokens,
        FunctionItem::tokens(
            "override public",
            method,
            &[Parameter {
                name: "... domains",
                ty: None,
                default: None,
            }],
            Some("void"),
            &body,
        ),
    );
    tokens
}

/// `addPreloadedRSLHandler` body (replays the recorded domain
/// parameters against each preloaded RSL's content).
fn add_preloaded_handler_body() -> Tokens {
    let domain_if = |flag: &str, params: &str, prop: &str| {
        let prop_token = quoted(prop);
        IfItem::tokens(
            &quote!($flag && $params),
            &ForInItem::tokens(
                &quote!(domains),
                &quote!($params),
                true,
                &IfStatementItem::tokens(
                    &quote!($(&prop_token) in loaderInfo.content),
                    &quote!(loaderInfo.content[$prop_token].apply(null, domains);),
                    None,
                ),
            ),
            None,
        )
    };
    seq(&[
        VariableItem::tokens(
            "",
            false,
            "loaderInfo",
            Some("LoaderInfo"),
            Some(&quote!(event.loaderInfo)),
        ),
        IfStatementItem::tokens(
            &quote!(!loaderInfo || !loaderInfo.content),
            &ReturnItem::tokens(None),
            None,
        ),
        // No semicolon in the reference template (`var domains:Array`).
        quote!(var domains:Array),
        domain_if(
            "allowDomainsInNewRSLs",
            "_allowDomainParameters",
            "allowDomainInRSL",
        ),
        domain_if(
            "allowInsecureDomainsInNewRSLs",
            "_allowInsecureDomainParameters",
            "allowInsecureDomainInRSL",
        ),
    ])
}
