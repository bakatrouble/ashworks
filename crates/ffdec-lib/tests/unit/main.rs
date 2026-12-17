// SPDX-License-Identifier: LGPL-3.0-or-later
//! Unit tests for `ffdec-lib`, including ports of FFDec's own
//! TestNG tests (`libsrc/ffdec_lib/test/...`), one file per Java
//! test class where ported.

mod avm2_alchemy_test;
mod avm2_asm_test;
mod avm2_branch_hooks_test;
mod avm2_call_slot_items_test;
mod avm2_check_loop_test;
mod avm2_clauses_test;
mod avm2_code_test;
mod avm2_construct_items_test;
mod avm2_construction_test;
mod avm2_convert_coerce_set_local_test;
mod avm2_debug_xml_test;
mod avm2_decode_test;
mod avm2_executing_test;
mod avm2_final_hooks_test;
mod avm2_final_process_test;
mod avm2_foundations_test;
mod avm2_get_set_items_test;
mod avm2_graph_source_test;
mod avm2_graph_test;
mod avm2_inc_dec_items_test;
mod avm2_ins_behavior_test;
mod avm2_instructions_test;
mod avm2_jumps_test;
mod avm2_leaf_items_test;
mod avm2_model_items_test;
mod avm2_offset_edit_test;
mod avm2_operations_items_test;
mod avm2_other_test;
mod avm2_property_fixture;
mod avm2_property_items_test;
mod avm2_sdt_probe_test;
mod avm2_subpackages_test;
mod avm2_to_graph_items_test;
mod avm2_trait_asm_test;
mod avm2_types_localregs_test;
mod avm2_value_items_test;
mod conditional_tails_test;
mod final_process_test;
mod foundations;
mod graph_part_marked_array_list_test;
mod graph_print_test;
mod graph_test;
mod graph_translate_test;
mod loop_detector_oracle_test;
mod loop_detector_switch_test;
mod loop_detector_test;
mod model_items;
mod precontinues_test;
mod process_test;
mod source_generator_test;
mod structural_items;
mod translate_stack_test;
mod translate_test;
