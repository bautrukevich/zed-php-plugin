(function() {
    var type_impls = Object.fromEntries([["serde",[]],["serde_core",[]],["wit_bindgen",[]],["zed_extension_api",[]]]);
    if (window.register_type_impls) {
        window.register_type_impls(type_impls);
    } else {
        window.pending_type_impls = type_impls;
    }
})()
//{"start":55,"fragment_lengths":[12,18,19,25]}