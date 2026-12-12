/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg_attr(crown, allow(crown::jscontext_first_arg))]

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crossbeam_channel::Sender;
use js::context::JSContext;
use satellite_macros::dom_struct;
use stylo_atoms::Atom;

#[cfg(feature = "devtools")]
use crate::base::generic_channel::GenericCallback;
use crate::base::id::PipelineId;
use crate::constellation_traits::ScriptToConstellationSender;
#[cfg(feature = "devtools")]
use crate::devtools_traits::ScriptToDevtoolsControlMsg;
use crate::embedder_traits::ScriptToEmbedderChan;
use crate::net_traits::ResourceThreads;
use crate::net_traits::image_cache::ImageCache;
use crate::net_traits::request::{NetworkPartitionKey, UpgradeInsecureNavigations};
use crate::profile_traits::{mem, time};
use crate::script::dom::Window;
use crate::script::dom::bindings::inheritance::Castable;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::trace::{CustomTraceable, HashMapTracedValues};
use crate::script::dom::bindings::utils::define_all_exposed_interfaces;
use crate::script::dom::globalscope::GlobalScope;
use crate::script::dom::paintworkletglobalscope::PaintWorkletGlobalScope;
#[cfg(feature = "testbinding")]
use crate::script::dom::testworkletglobalscope::TestWorkletGlobalScope;
#[cfg(feature = "webgpu")]
use crate::script::dom::webgpu::identityhub::IdentityHub;
use crate::script::dom::worklet::WorkletExecutor;
use crate::script::messaging::MainThreadScriptMsg;
use crate::script::realms::enter_auto_realm;
use crate::script::runtime::job_queue::job_queue_microtask_checkpoint;
use crate::script::scripting::script_module::{ModuleRequest, ModuleStatus};
use crate::script::tasks::task::TaskCanceller;
use crate::script::tasks::task_manager::TaskManager;
use crate::script_bindings::cell::DomRefCell;
use crate::script_traits::Painter;
use crate::storage_traits::StorageThreads;
use crate::url::{ImmutableOrigin, MutableOrigin, ServoUrl};

#[dom_struct]
/// <https://drafts.css-houdini.org/worklets/#workletglobalscope>
pub(crate) struct WorkletGlobalScope {
    /// The global for this worklet.
    globalscope: GlobalScope,
    /// The base URL for this worklet.
    #[no_trace]
    base_url: ServoUrl,
    /// Sender back to the script thread
    to_script_thread_sender: Sender<MainThreadScriptMsg>,
    /// Worklet task executor
    executor: WorkletExecutor,

    #[no_trace]
    /// The pipeline that created this worklet.
    pipeline_id: PipelineId,

    #[no_trace]
    origin: MutableOrigin,

    /// The [`TaskManager`] for this [`WorkletGlobalScope`].
    #[conditional_malloc_size_of]
    task_manager: Rc<TaskManager>,

    #[conditional_malloc_size_of]
    closing: Arc<AtomicBool>,

    /// module map is used when importing JavaScript modules
    /// <https://html.spec.whatwg.org/multipage/#concept-settings-object-module-map>
    #[ignore_malloc_size_of = "mozjs"]
    module_map: DomRefCell<HashMapTracedValues<ModuleRequest, ModuleStatus>>,

    /// The site of the top-level document of the window that owns this worklet.
    #[no_trace]
    network_partition_key: DomRefCell<NetworkPartitionKey>,
}

impl WorkletGlobalScope {
    /// Create a new heap-allocated `WorkletGlobalScope`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        scope_type: WorkletGlobalScopeType,
        pipeline_id: PipelineId,
        base_url: ServoUrl,
        inherited_secure_context: Option<bool>,
        executor: WorkletExecutor,
        init: &WorkletGlobalScopeInit,
        cx: &mut JSContext,
        closing: Arc<AtomicBool>,
    ) -> DomRoot<WorkletGlobalScope> {
        let scope: DomRoot<WorkletGlobalScope> = match scope_type {
            #[cfg(feature = "testbinding")]
            WorkletGlobalScopeType::Test => DomRoot::upcast(TestWorkletGlobalScope::new(
                pipeline_id,
                base_url,
                inherited_secure_context,
                executor,
                init,
                cx,
                closing,
            )),
            WorkletGlobalScopeType::Paint => DomRoot::upcast(PaintWorkletGlobalScope::new(
                cx,
                pipeline_id,
                base_url,
                inherited_secure_context,
                executor,
                init,
                closing,
            )),
        };

        let mut realm = enter_auto_realm(cx, &*scope);
        let mut realm = realm.current_realm();
        define_all_exposed_interfaces(&mut realm, scope.upcast());

        scope
    }

    /// Create a new stack-allocated `WorkletGlobalScope`.
    pub(crate) fn new_inherited(
        pipeline_id: PipelineId,
        base_url: ServoUrl,
        inherited_secure_context: Option<bool>,
        executor: WorkletExecutor,
        init: &WorkletGlobalScopeInit,
        closing: Arc<AtomicBool>,
    ) -> Self {
        let script_event_loop_sender = executor.event_loop_sender();

        Self {
            globalscope: GlobalScope::new_inherited(
                #[cfg(feature = "devtools")]
                init.devtools_chan.clone(),
                init.mem_profiler_chan.clone(),
                init.time_profiler_chan.clone(),
                init.script_to_constellation_sender.clone(),
                init.to_embedder_sender.clone(),
                init.resource_threads.clone(),
                init.storage_threads.clone(),
                base_url.clone(),
                None,
                #[cfg(feature = "webgpu")]
                init.gpu_id_hub.clone(),
                inherited_secure_context,
                init.inherited_upgrade_insecure_navigations_set.clone(),
                false,
            ),
            base_url,
            to_script_thread_sender: init.to_script_thread_sender.clone(),
            executor,
            pipeline_id,
            task_manager: Rc::new(TaskManager::new(
                Some(script_event_loop_sender),
                pipeline_id,
                Some(TaskCanceller {
                    cancelled: closing.clone(),
                }),
            )),
            origin: MutableOrigin::new(ImmutableOrigin::new_opaque()),
            closing,
            module_map: Default::default(),
            network_partition_key: Default::default(),
        }
    }

    pub(crate) fn network_partition_key(&self) -> NetworkPartitionKey {
        self.network_partition_key.borrow().clone()
    }

    pub(crate) fn set_network_partition_key(&self, network_partition_key: NetworkPartitionKey) {
        *self.network_partition_key.borrow_mut() = network_partition_key;
    }

    pub(crate) fn module_map(
        &self,
    ) -> &DomRefCell<HashMapTracedValues<ModuleRequest, ModuleStatus>> {
        &self.module_map
    }

    pub(crate) fn origin(&self) -> MutableOrigin {
        self.origin.clone()
    }

    pub(crate) fn pipeline_id(&self) -> PipelineId {
        self.pipeline_id
    }

    /// Register a paint worklet to the script thread.
    pub(crate) fn register_paint_worklet(
        &self,
        name: Atom,
        properties: Vec<Atom>,
        painter: Box<dyn Painter>,
    ) {
        self.to_script_thread_sender
            .send(MainThreadScriptMsg::RegisterPaintWorklet {
                pipeline_id: self.globalscope.pipeline_id(),
                name,
                properties,
                painter,
            })
            .expect("Worklet thread outlived script thread.");
    }

    /// The base URL of this global.
    pub(crate) fn base_url(&self) -> ServoUrl {
        self.base_url.clone()
    }

    /// The worklet executor.
    pub(crate) fn executor(&self) -> WorkletExecutor {
        self.executor.clone()
    }

    pub(crate) fn task_manager(&self) -> Rc<TaskManager> {
        self.task_manager.clone()
    }

    pub(crate) fn perform_a_microtask_checkpoint(&self, cx: &mut JSContext) {
        if !self.closing.load(Ordering::SeqCst) {
            job_queue_microtask_checkpoint(cx, vec![DomRoot::from_ref(&self.globalscope)]);
        }
    }
}

impl From<&Window> for WorkletGlobalScopeInit {
    fn from(window: &Window) -> Self {
        let global_scope = window.as_global_scope();

        WorkletGlobalScopeInit {
            to_script_thread_sender: window.main_thread_script_chan().clone(),
            resource_threads: global_scope.resource_threads().clone(),
            storage_threads: global_scope.storage_threads().clone(),
            mem_profiler_chan: global_scope.mem_profiler_chan().clone(),
            time_profiler_chan: global_scope.time_profiler_chan().clone(),
            #[cfg(feature = "devtools")]
            devtools_chan: global_scope.devtools_chan().cloned(),
            script_to_constellation_sender: global_scope.script_to_constellation_chan().sender,
            to_embedder_sender: global_scope.script_to_embedder_chan().clone(),
            image_cache: global_scope.image_cache(),
            #[cfg(feature = "webgpu")]
            gpu_id_hub: global_scope.wgpu_id_hub(),
            inherited_upgrade_insecure_navigations_set: window
                .as_global_scope()
                .upgrade_insecure_navigations_set()
                .clone(),
        }
    }
}

/// Resources required by workletglobalscopes
#[derive(Clone)]
pub(crate) struct WorkletGlobalScopeInit {
    /// Channel to the main script thread
    pub(crate) to_script_thread_sender: Sender<MainThreadScriptMsg>,
    /// Channel to a resource thread
    pub(crate) resource_threads: ResourceThreads,
    /// Channels to the [`StorageThreads`].
    pub(crate) storage_threads: StorageThreads,
    /// Channel to the memory profiler
    pub(crate) mem_profiler_chan: mem::ProfilerChan,
    /// Channel to the time profiler
    pub(crate) time_profiler_chan: time::ProfilerChan,
    /// Channel to devtools
    #[cfg(feature = "devtools")]
    pub(crate) devtools_chan: Option<GenericCallback<ScriptToDevtoolsControlMsg>>,
    /// Messages to send to the Embedder
    pub(crate) to_embedder_sender: ScriptToEmbedderChan,
    /// The image cache
    pub(crate) image_cache: Arc<dyn ImageCache>,
    /// Identity manager for WebGPU resources
    #[cfg(feature = "webgpu")]
    pub(crate) gpu_id_hub: Arc<IdentityHub>,
    pub(crate) script_to_constellation_sender: ScriptToConstellationSender,
    /// <https://w3c.github.io/webappsec-upgrade-insecure-requests/#upgrade-insecure-navigations-set>
    pub(crate) inherited_upgrade_insecure_navigations_set: HashSet<UpgradeInsecureNavigations>,
}

/// <https://drafts.css-houdini.org/worklets/#worklet-global-scope-type>
#[derive(Clone, Copy, Debug, JSTraceable, MallocSizeOf)]
pub(crate) enum WorkletGlobalScopeType {
    /// A servo-specific testing worklet
    #[cfg(feature = "testbinding")]
    Test,
    /// A paint worklet
    Paint,
}
