use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::actions::{ActionResponse, ScraperAction};
use super::scraper::config::ScraperRequestHeaderRaw;
use super::scraper_data_node::{ScraperDataNode, ScraperOutputType};

mod append_static_items;
mod apply_actions_to_field;
mod compute_items_field;
mod copy_item_fields;
mod derive_pagination;
mod intervals;
pub use intervals::{JoinItems, NormalizeIntervals};
mod extract_regex_items;
mod fetch_actions_to_field;
mod fetch_regex_items_from_items;
mod filter_fields;
mod filter_items;
mod group_items_by_header;
mod math_helpers;
mod merge_items_by_field;
mod node_helpers;
mod offset_items_field;
mod pivot_items_by_index;
mod project_json_relations;
mod regex_helpers;
mod set_nested_fields;
mod sort_items;
mod types;
mod zip_fields;

// Re-export the shared building blocks so the rest of the crate keeps
// importing them from `crate::scrapyfy::post_processes` without having to
// know about the inner module split.
pub(crate) use math_helpers::{
    evaluate_math_expression, format_math_result, list_template_placeholders,
};
pub use sort_items::ScraperSortMethod;
pub use types::{
    ScraperComputedFieldVariable, ScraperComputedFieldVariableScope, ScraperFieldMapping,
    ScraperGeneratedField, ScraperNestedFieldDefinition, ScraperNestedFieldLookup,
    ScraperPostProcessContext, ScraperRegexItemEntry,
};

/// Applies one action of a post-process pipeline with the request-scoped
/// dynamic variables produced during extraction.
///
/// Post-process pipelines used to run actions without a variable store, which
/// left `{@name}` placeholders unresolved even when the owning request had
/// already extracted them. Dynamic variables are scoped to that request, so
/// they are exposed here with the same fallback semantics as
/// [`ScraperAction::apply`]: a failing action keeps the values it received.
///
/// # Arguments
///
/// * `action` - Action declared by a post-process step or entry.
/// * `texts` - Values produced by the previous actions of the pipeline.
/// * `context` - Runtime context supplying parameters, request URL, response
///   body, and dynamic variables.
///
/// # Returns
///
/// The transformed values, or the original input when the action fails.
pub(super) fn apply_action_with_variables(
    action: &ScraperAction,
    texts: Vec<String>,
    context: &ScraperPostProcessContext<'_>,
) -> Vec<String> {
    apply_action_with_response(
        action,
        texts,
        context.params,
        context.request_url,
        context.response_body,
        context.dynamic_variables,
    )
}

/// Applies one post-process action against explicit response metadata.
///
/// This is the primitive shared by post-process steps that hold borrowed
/// pieces of [`ScraperPostProcessContext`] instead of the context itself, such
/// as regex helpers running against a fetched sub-response.
///
/// # Arguments
///
/// * `action` - Action declared by a post-process step or entry.
/// * `texts` - Values produced by the previous actions of the pipeline.
/// * `params` - Runtime template values available to formatting actions.
/// * `request_url` - URL of the response exposed to the action.
/// * `response_body` - Optional body of the response exposed to the action.
/// * `dynamic_variables` - Request-scoped dynamic variables to resolve.
///
/// # Returns
///
/// The transformed values, or the original input when the action fails.
pub(super) fn apply_action_with_response(
    action: &ScraperAction,
    texts: Vec<String>,
    params: &HashMap<String, String>,
    request_url: &str,
    response_body: Option<&str>,
    dynamic_variables: &std::sync::Mutex<super::query_helpers::DynamicTemplateVariables>,
) -> Vec<String> {
    let fallback = texts.clone();
    action
        .apply_with_dynamic_variables(
            &None,
            texts,
            params,
            ActionResponse {
                request_url,
                response_body,
                response_json: None,
            },
            Some(dynamic_variables),
        )
        .unwrap_or(fallback)
}

mod definitions;
pub use definitions::ScraperPostProcess;

impl ScraperPostProcess {
    /// Returns the serde default for `FilterItems::keep_matching`.
    fn default_keep_matching() -> bool {
        true
    }

    /// Validates one post-process definition before scraper execution.
    ///
    /// # Arguments
    ///
    /// * `owner` - Human-readable owner name used in error messages.
    ///
    /// # Errors
    ///
    /// Returns an error when the post-process configuration is invalid (bad
    /// regex, empty field name, invalid math expression, etc.).
    pub fn validate(&self, owner: &str) -> Result<()> {
        match self {
            Self::JoinItems { options } => options.validate(),
            Self::NormalizeIntervals { options } => options.validate(),
            ScraperPostProcess::ZipFields {
                source,
                values_field,
            } => {
                anyhow::ensure!(
                    !source.trim().is_empty() && !values_field.trim().is_empty(),
                    "{owner} zip_fields requires non-empty source and values_field"
                );
                Ok(())
            }

            ScraperPostProcess::ProjectJsonRelations {
                target,
                pointer,
                key,
                relations,
                pattern,
                template,
                values_field,
                pairs_field,
                from_field,
                to_field,
            } => project_json_relations::validate(
                owner,
                target,
                pointer,
                key,
                relations,
                pattern,
                template,
                values_field,
                pairs_field,
                from_field,
                to_field,
            ),
            ScraperPostProcess::ApplyActionsToField {
                source,
                target,
                actions,
                ..
            } => apply_actions_to_field::validate(owner, source, target, actions),
            ScraperPostProcess::CopyItemFields { source, fields } => {
                copy_item_fields::validate(owner, source, fields)
            }
            ScraperPostProcess::FetchActionsToField {
                source,
                target,
                request_actions,
                actions,
                ..
            } => fetch_actions_to_field::validate(owner, source, target, actions, request_actions),
            ScraperPostProcess::ExtractRegexItems {
                target_field,
                pattern,
                entries,
                ..
            } => extract_regex_items::validate(owner, target_field.as_deref(), pattern, entries),
            ScraperPostProcess::OffsetItemsField {
                source,
                nested_source,
                field,
                target,
                default,
                default_field,
                ..
            } => offset_items_field::validate(
                owner,
                source,
                nested_source.as_deref(),
                field,
                target,
                default.as_ref(),
                default_field.as_deref(),
            ),
            ScraperPostProcess::FetchRegexItemsFromItems {
                pattern,
                entries,
                request_actions,
                request_headers,
                ..
            } => fetch_regex_items_from_items::validate(
                owner,
                pattern,
                entries,
                request_actions,
                request_headers,
            ),
            ScraperPostProcess::FilterItems { pattern, .. } => {
                filter_items::validate(owner, pattern)
            }
            ScraperPostProcess::FilterFields {
                pattern, remove, ..
            } => filter_fields::validate(owner, pattern, remove),
            ScraperPostProcess::RemoveFields { fields } => {
                if fields.iter().any(|field| field.trim().is_empty()) {
                    anyhow::bail!("remove_fields for {} contains an empty field path", owner);
                }
                Ok(())
            }
            ScraperPostProcess::GroupItemsByHeader { .. } => group_items_by_header::validate(),
            ScraperPostProcess::PivotItemsByIndex { .. } => pivot_items_by_index::validate(),
            ScraperPostProcess::ComputeItemsField {
                source,
                nested_source,
                target,
                expression,
                variables,
            } => compute_items_field::validate(
                owner,
                source,
                nested_source.as_deref(),
                target,
                expression,
                variables,
            ),
            ScraperPostProcess::DerivePagination {
                source,
                entries_field,
                current_page_field,
                total_pages_field,
                have_more_field,
                next_value_field,
                next_param,
                source_params_target,
                page_size_field,
                infer_from_full_page_field,
                ..
            } => derive_pagination::validate(
                owner,
                source.as_deref(),
                entries_field,
                current_page_field,
                total_pages_field.as_deref(),
                have_more_field,
                next_value_field.as_deref(),
                next_param,
                source_params_target,
                page_size_field.as_deref(),
                infer_from_full_page_field.as_deref(),
            ),
            ScraperPostProcess::AppendStaticItems {
                target,
                items,
                unique_field,
            } => append_static_items::validate(owner, target, items, unique_field.as_deref()),
            ScraperPostProcess::MergeItemsByField {
                source,
                field,
                merge_fields,
            } => merge_items_by_field::validate(owner, source, field, merge_fields),
            ScraperPostProcess::SetNestedFields {
                source,
                nested_source,
                fields,
            } => set_nested_fields::validate(owner, source, nested_source, fields),
            ScraperPostProcess::SortItems { source, field, .. } => {
                sort_items::validate(owner, source, field)
            }
        }
    }

    /// Applies this post-process to one extracted root node.
    ///
    /// # Arguments
    ///
    /// * `root` - Root node that owns the produced/extracted data.
    /// * `context` - Runtime context exposed to the post-process actions.
    ///
    /// # Errors
    ///
    /// Returns an error when one of the post-process steps (typically an HTTP
    /// fetch or a math expression evaluation) fails.
    pub async fn apply(
        &self,
        root: &mut ScraperDataNode,
        context: &ScraperPostProcessContext<'_>,
    ) -> Result<()> {
        match self {
            Self::JoinItems { options } => {
                options.apply(root);
                Ok(())
            }
            Self::NormalizeIntervals { options } => options.apply(root, context),
            ScraperPostProcess::ZipFields {
                source,
                values_field,
            } => {
                zip_fields::apply(root, &node_helpers::split_path(source), values_field);
                Ok(())
            }

            ScraperPostProcess::ProjectJsonRelations {
                target,
                pointer,
                key,
                relations,
                pattern,
                template,
                values_field,
                pairs_field,
                from_field,
                to_field,
            } => project_json_relations::apply(
                root,
                context,
                target,
                pointer,
                key,
                relations,
                pattern,
                template,
                values_field,
                pairs_field,
                from_field,
                to_field,
            ),
            ScraperPostProcess::ApplyActionsToField {
                source,
                target,
                output_type,
                actions,
            } => {
                apply_actions_to_field::apply(root, context, source, target, *output_type, actions);
                Ok(())
            }
            ScraperPostProcess::FetchActionsToField {
                source,
                target,
                output_type,
                request_actions,
                actions,
            } => {
                fetch_actions_to_field::apply(
                    root,
                    context,
                    source,
                    target,
                    *output_type,
                    request_actions,
                    actions,
                )
                .await
            }
            ScraperPostProcess::CopyItemFields { source, fields } => {
                copy_item_fields::apply(root, source, fields);
                Ok(())
            }
            ScraperPostProcess::ExtractRegexItems {
                source,
                target,
                target_field,
                pattern,
                entries,
            } => {
                extract_regex_items::apply(
                    root,
                    context,
                    source,
                    target,
                    target_field.as_deref(),
                    pattern,
                    entries,
                );
                Ok(())
            }
            ScraperPostProcess::OffsetItemsField {
                source,
                nested_source,
                field,
                target,
                offset,
                default,
                default_field,
            } => {
                offset_items_field::apply(
                    root,
                    source,
                    nested_source.as_deref(),
                    field,
                    target,
                    *offset,
                    default.as_ref(),
                    default_field.as_deref(),
                );
                Ok(())
            }
            ScraperPostProcess::FilterItems {
                source,
                field,
                pattern,
                keep_matching,
            } => {
                filter_items::apply(root, source, field, pattern, *keep_matching);
                Ok(())
            }
            ScraperPostProcess::FilterFields {
                source,
                field,
                pattern,
                keep_matching,
                remove,
            } => {
                filter_fields::apply(root, source, field, pattern, *keep_matching, remove);
                Ok(())
            }
            ScraperPostProcess::RemoveFields { fields } => {
                for field in fields {
                    node_helpers::remove_node(root, field);
                }
                Ok(())
            }
            ScraperPostProcess::FetchRegexItemsFromItems {
                source,
                request_field,
                request_template,
                request_actions,
                request_headers,
                request_method,
                response_pointer,
                target,
                target_per_source,
                pattern,
                entries,
                response_pattern,
                response_entries,
                copy_item_fields,
            } => {
                fetch_regex_items_from_items::apply(
                    root,
                    context,
                    source,
                    request_field,
                    request_template.as_deref(),
                    request_actions,
                    request_headers,
                    *request_method,
                    response_pointer.as_deref(),
                    target,
                    *target_per_source,
                    pattern,
                    entries,
                    response_pattern.as_deref(),
                    response_entries,
                    copy_item_fields,
                )
                .await
            }
            ScraperPostProcess::GroupItemsByHeader {
                source,
                target,
                is_header_field,
                label_field,
                entries_field,
                skip_fields,
                first_label,
                remove_item_fields,
                remove_source,
            } => {
                group_items_by_header::apply(
                    root,
                    group_items_by_header::HeaderGroupingOptions {
                        source,
                        target,
                        is_header_field,
                        label_field,
                        entries_field,
                        skip_fields,
                        first_label: first_label.as_deref(),
                        remove_item_fields,
                        remove_source: *remove_source,
                    },
                );
                Ok(())
            }
            ScraperPostProcess::PivotItemsByIndex {
                source,
                target,
                values_field,
                nested_field,
                nested_value_field,
                sort_by,
                copy_item_fields,
                copy_root_fields,
                promote_first_nested_fields,
                copy_target_fields,
                generated_fields,
            } => {
                pivot_items_by_index::apply(
                    root,
                    source,
                    target,
                    values_field,
                    nested_field,
                    nested_value_field,
                    sort_by.as_deref(),
                    copy_item_fields,
                    copy_root_fields,
                    promote_first_nested_fields,
                    copy_target_fields,
                    generated_fields,
                    context.params,
                );
                Ok(())
            }
            ScraperPostProcess::ComputeItemsField {
                source,
                nested_source,
                target,
                expression,
                variables,
            } => compute_items_field::apply(
                root,
                context,
                source,
                nested_source.as_deref(),
                target,
                expression,
                variables,
            ),
            ScraperPostProcess::DerivePagination {
                source,
                entries_field,
                current_page_field,
                total_pages_field,
                have_more_field,
                next_value_field,
                next_param,
                source_params_target,
                page_size_field,
                infer_from_full_page_field,
                remove_fields,
            } => {
                derive_pagination::apply(
                    root,
                    source.as_deref(),
                    entries_field,
                    current_page_field,
                    total_pages_field.as_deref(),
                    have_more_field,
                    next_value_field.as_deref(),
                    next_param,
                    source_params_target,
                    page_size_field.as_deref(),
                    infer_from_full_page_field.as_deref(),
                    remove_fields,
                );
                Ok(())
            }
            ScraperPostProcess::AppendStaticItems {
                target,
                items,
                unique_field,
            } => {
                append_static_items::apply(root, context, target, items, unique_field.as_deref());
                Ok(())
            }
            ScraperPostProcess::MergeItemsByField {
                source,
                field,
                merge_fields,
            } => {
                merge_items_by_field::apply(root, source, field, merge_fields);
                Ok(())
            }
            ScraperPostProcess::SetNestedFields {
                source,
                nested_source,
                fields,
            } => {
                set_nested_fields::apply(
                    root,
                    source,
                    nested_source,
                    fields,
                    context.params,
                    context.request_url,
                    context.dynamic_variables,
                );
                Ok(())
            }
            ScraperPostProcess::SortItems {
                source,
                field,
                method,
            } => {
                sort_items::apply(root, source, field, *method);
                Ok(())
            }
        }
    }
}
