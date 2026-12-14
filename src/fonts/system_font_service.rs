/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::borrow::ToOwned;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;

use app_units::Au;
use parking_lot::RwLock;
use rustc_hash::FxHashMap;
use satellite_macros::MallocSizeOf;
use style::values::computed::font::{GenericFontFamily, SingleFontFamily};
use webrender_api::{
    FontInstanceKey, FontInstanceOptions, FontInstancePlatformOptions, FontKey, FontVariation,
};

use crate::base::generic_channel::{self, GenericReceiver, GenericSender};
use crate::base::id::PainterId;
use crate::config::pref;
use crate::fonts::font_store::FontStore;
use crate::fonts::platform::font_list::{
    default_system_generic_font_family, for_each_available_family, for_each_local_font_face,
    for_each_variation, local_font_faces,
};
use crate::fonts_traits::{
    FontDescriptor, FontIdentifier, FontTemplate, FontTemplateRef, LocalFontFace,
    LocalFontFaceLookup, LowercaseFontFamilyName, SystemFontServiceMessage,
    SystemFontServiceProxySender,
};
use crate::malloc_size_of::MallocSizeOf as MallocSizeOfTrait;
use crate::paint_api::CrossProcessPaintApi;
use crate::profile_traits::mem::{
    ProcessReports, ProfilerChan, Report, ReportKind, ReportsChan, perform_memory_report,
};
use crate::profile_traits::path;

/// A `local()` name, and where to send the face it names once that is final.
type LocalFontFaceRequest = (String, GenericSender<LocalFontFaceLookup>);

/// The installed faces by full font name and PostScript name, in ASCII
/// lowercase, as `local()` matching ignores ASCII case, filled in by the thread
/// that indexes them.
#[derive(Default)]
struct LocalFontFaceIndex {
    faces: RwLock<FxHashMap<String, LocalFontFace>>,
    /// Whether every installed face has been indexed.
    complete: AtomicBool,
}

impl LocalFontFaceIndex {
    /// The answer to a lookup of `name`, from the faces indexed so far. A face
    /// found is final, as the first face with a name keeps it; finding none is
    /// final only once every face has been indexed.
    fn look_up(&self, name: &str) -> LocalFontFaceLookup {
        // Read `complete` first: if it was set, every face was indexed before.
        let complete = self.complete.load(Ordering::Acquire);
        let face = self.faces.read().get(&name.to_ascii_lowercase()).cloned();
        LocalFontFaceLookup {
            complete: complete || face.is_some(),
            face,
        }
    }
}

/// Spawn a thread that indexes the installed faces into the returned index,
/// so that a `local()` name that matches nothing costs a hash lookup, not a
/// pass over every face. The service thread answers lookups from the index;
/// one that waits for a final answer while indexing goes on is sent to the
/// returned sender, and answered when its face is indexed or indexing ends.
/// The thread ends once it has indexed every face and the sender is dropped.
/// `None` if the thread could not be started.
fn spawn_local_font_face_index()
-> Option<(mpsc::Sender<LocalFontFaceRequest>, Arc<LocalFontFaceIndex>)> {
    let (sender, receiver) = mpsc::channel::<LocalFontFaceRequest>();
    let index = Arc::new(LocalFontFaceIndex::default());
    let thread_index = index.clone();
    // Taken here, on the font service thread, which also matches families.
    let faces = local_font_faces();
    thread::Builder::new()
        .name("LocalFontFaces".to_owned())
        .spawn(move || {
            let index = thread_index;
            let mut waiting: Vec<LocalFontFaceRequest> = Vec::new();
            for_each_local_font_face(faces, |names, template, family_names| {
                {
                    let mut faces = index.faces.write();
                    for name in names {
                        // The first face with a name keeps it.
                        faces
                            .entry(name.to_ascii_lowercase())
                            .or_insert_with(|| LocalFontFace {
                                template: template.clone(),
                                family_names: family_names.clone(),
                            });
                    }
                }
                waiting.extend(receiver.try_iter());
                waiting.retain(|(name, result_sender)| {
                    let lookup = index.look_up(name);
                    if !lookup.complete {
                        return true;
                    }
                    let _ = result_sender.send(lookup);
                    false
                });
            });
            index.complete.store(true, Ordering::Release);
            for (name, result_sender) in waiting.into_iter().chain(receiver) {
                let _ = result_sender.send(index.look_up(&name));
            }
        })
        .ok()?;
    Some((sender, index))
}

#[derive(Default, MallocSizeOf)]
struct ResolvedGenericFontFamilies {
    default: OnceCell<LowercaseFontFamilyName>,
    serif: OnceCell<LowercaseFontFamilyName>,
    sans_serif: OnceCell<LowercaseFontFamilyName>,
    monospace: OnceCell<LowercaseFontFamilyName>,
    fantasy: OnceCell<LowercaseFontFamilyName>,
    cursive: OnceCell<LowercaseFontFamilyName>,
    system_ui: OnceCell<LowercaseFontFamilyName>,
}

#[derive(Eq, Hash, MallocSizeOf, PartialEq)]
struct FontInstancesMapKey {
    font_key: FontKey,
    pt_size: Au,
    variations: Vec<FontVariation>,
    painter_id: PainterId,
    font_instance_options: FontInstanceOptions,
    font_instance_platform_options: FontInstancePlatformOptions,
}

/// The system font service. There is one of these for every Servo instance. This is a thread,
/// responsible for reading the list of system fonts, handling requests to match against
/// them, and ensuring that only one copy of system font data is loaded at a time.
#[derive(MallocSizeOf)]
pub struct SystemFontService {
    port: GenericReceiver<SystemFontServiceMessage>,
    local_families: FontStore,
    paint_api: CrossProcessPaintApi,
    // keys already have the IdNamespace for webrender
    webrender_fonts: HashMap<(FontIdentifier, PainterId), FontKey>,
    font_instances: HashMap<FontInstancesMapKey, FontInstanceKey>,
    generic_fonts: ResolvedGenericFontFamilies,

    /// This is an optimization that allows the [`SystemFontService`] to send font data to
    /// `Paint` asynchronously for creating WebRender fonts, while immediately
    /// returning a font key for that data. Once the free keys are exhausted, the
    /// [`SystemFontService`] will fetch a new batch.
    /// TODO: We currently do not delete the free keys if a `WebView` is removed.
    free_font_keys: FxHashMap<PainterId, Vec<FontKey>>,

    /// This is an optimization that allows the [`SystemFontService`] to create WebRender font
    /// instances in `Paint` asynchronously, while immediately returning a font
    /// instance key for the instance. Once the free keys are exhausted, the
    /// [`SystemFontService`] will fetch a new batch.
    free_font_instance_keys: FxHashMap<PainterId, Vec<FontInstanceKey>>,

    /// Where to send `local()` lookups: the thread that indexes the installed
    /// faces by name and answers them. Indexing reads every face, and on some
    /// platforms every font file, so it runs on its own thread, not holding up
    /// other requests here, and starts when the font list is read, so that the
    /// index is usually ready before a page asks, and covers the same fonts as
    /// that list; one that asks sooner need not be kept waiting. It is not left
    /// until the first `local()` lookup: that page would wait for every face
    /// before trying its next source. `None` once that thread has ended
    /// without answering, as when reading a face panicked; it is not started
    /// again, as it would fail the same way, and `local()` then finds nothing.
    #[ignore_malloc_size_of = "A channel and an index of the installed faces"]
    local_font_faces: Option<(mpsc::Sender<LocalFontFaceRequest>, Arc<LocalFontFaceIndex>)>,
}

impl SystemFontService {
    pub fn spawn(
        paint_api: CrossProcessPaintApi,
        memory_profiler_sender: ProfilerChan,
    ) -> SystemFontServiceProxySender {
        let (sender, receiver) = generic_channel::channel().unwrap();
        let memory_reporter_sender = sender.clone();

        thread::Builder::new()
            .name("SystemFontService".to_owned())
            .spawn(move || {
                let mut cache = SystemFontService {
                    port: receiver,
                    local_families: Default::default(),
                    paint_api,
                    webrender_fonts: HashMap::new(),
                    font_instances: HashMap::new(),
                    generic_fonts: Default::default(),
                    free_font_keys: Default::default(),
                    free_font_instance_keys: Default::default(),
                    local_font_faces: None,
                };

                cache.refresh_local_families();

                memory_profiler_sender.run_with_memory_reporting(
                    || cache.run(),
                    "system-fonts".to_owned(),
                    memory_reporter_sender,
                    SystemFontServiceMessage::CollectMemoryReport,
                );
            })
            .expect("Thread spawning failed");

        SystemFontServiceProxySender(sender)
    }

    fn run(&mut self) {
        loop {
            let msg = self.port.recv().unwrap();

            let _span = crate::profile_traits::trace_span!("SystemFontServiceMessage").entered();
            match msg {
                SystemFontServiceMessage::GetFontTemplates(
                    font_descriptor,
                    font_family,
                    result_sender,
                ) => {
                    let _ =
                        result_sender.send(self.get_font_templates(font_descriptor, font_family));
                },
                SystemFontServiceMessage::GetLocalFontFace(name, wait, result_sender) => {
                    self.find_local_font_face(name, wait, result_sender);
                },
                SystemFontServiceMessage::GetFontInstance(
                    painter_id,
                    identifier,
                    pt_size,
                    font_instance_options,
                    font_instance_platform_options,
                    variations,
                    result,
                ) => {
                    let _ = result.send(self.get_font_instance(
                        painter_id,
                        identifier,
                        pt_size,
                        font_instance_options,
                        font_instance_platform_options,
                        variations,
                    ));
                },
                SystemFontServiceMessage::GetFontKey(painter_id, result_sender) => {
                    self.fetch_font_keys_if_needed(painter_id);

                    let _ = result_sender.send(
                        self.free_font_keys
                            .get_mut(&painter_id)
                            .expect("We just filled the keys")
                            .pop()
                            .unwrap(),
                    );
                },
                SystemFontServiceMessage::GetFontInstanceKey(painter_id, result_sender) => {
                    self.fetch_font_keys_if_needed(painter_id);
                    let _ = result_sender.send(
                        self.free_font_instance_keys
                            .get_mut(&painter_id)
                            .expect("We just filled the keys")
                            .pop()
                            .unwrap(),
                    );
                },
                SystemFontServiceMessage::PrefetchFontKeys(painter_id) => {
                    self.fetch_font_keys_if_needed(painter_id);
                },
                SystemFontServiceMessage::CollectMemoryReport(report_sender) => {
                    self.collect_memory_report(report_sender);
                },
                SystemFontServiceMessage::Ping => (),
                SystemFontServiceMessage::Exit(result) => {
                    let _ = result.send(());
                    break;
                },
            }
        }
    }

    fn collect_memory_report(&self, report_sender: ReportsChan) {
        perform_memory_report(|ops| {
            let reports = vec![Report {
                path: path!["system-fonts"],
                kind: ReportKind::ExplicitSystemHeapSize,
                size: self.size_of(ops),
            }];
            report_sender.send(ProcessReports::new(reports));
        });
    }

    #[satellite_macros::instrument(skip_all)]
    fn fetch_font_keys_if_needed(&mut self, painter_id: PainterId) {
        let free_font_keys = self.free_font_keys.entry(painter_id).or_default();
        let free_font_instance_keys = self.free_font_instance_keys.entry(painter_id).or_default();
        if !free_font_keys.is_empty() && !free_font_instance_keys.is_empty() {
            return;
        }

        const FREE_FONT_KEYS_BATCH_SIZE: usize = 40;
        const FREE_FONT_INSTANCE_KEYS_BATCH_SIZE: usize = 40;
        let (mut new_font_keys, mut new_font_instance_keys) = self.paint_api.fetch_font_keys(
            FREE_FONT_KEYS_BATCH_SIZE - free_font_keys.len(),
            FREE_FONT_INSTANCE_KEYS_BATCH_SIZE - free_font_instance_keys.len(),
            painter_id,
        );

        free_font_keys.append(&mut new_font_keys);
        free_font_instance_keys.append(&mut new_font_instance_keys);
    }

    #[satellite_macros::instrument(skip_all)]
    fn get_font_templates(
        &mut self,
        font_descriptor: Option<FontDescriptor>,
        font_family: SingleFontFamily,
    ) -> Vec<FontTemplate> {
        let templates = self.find_font_templates(font_descriptor.as_ref(), &font_family);
        templates
            .into_iter()
            .map(|template| template.borrow().clone())
            .collect()
    }

    /// <https://drafts.csswg.org/css-fonts/#src-desc>: a `local()` name is
    /// matched against the full font name and the PostScript name of each
    /// installed face, ignoring ASCII case.
    fn find_local_font_face(
        &mut self,
        name: String,
        wait: bool,
        result_sender: GenericSender<LocalFontFaceLookup>,
    ) {
        let none = LocalFontFaceLookup {
            face: None,
            complete: true,
        };
        let Some((waiting_sender, index)) = &self.local_font_faces else {
            let _ = result_sender.send(none);
            return;
        };
        let lookup = index.look_up(&name);
        if lookup.complete || !wait {
            let _ = result_sender.send(lookup);
            return;
        }
        if let Err(mpsc::SendError((_, result_sender))) = waiting_sender.send((name, result_sender))
        {
            // The indexing thread is gone, so no face can be found.
            self.local_font_faces = None;
            let _ = result_sender.send(none);
        }
    }

    #[satellite_macros::instrument(skip_all)]
    fn refresh_local_families(&mut self) {
        self.local_families.clear();
        // If indexing cannot start, `local()` finds nothing.
        self.local_font_faces = spawn_local_font_face_index();
        for_each_available_family(|family_name| {
            self.local_families
                .families
                .entry(family_name.into())
                .or_default();
        });
    }

    #[satellite_macros::instrument(skip_all)]
    fn find_font_templates(
        &mut self,
        descriptor_to_match: Option<&FontDescriptor>,
        family: &SingleFontFamily,
    ) -> Vec<FontTemplateRef> {
        // TODO(Issue #188): look up localized font family names if canonical name not found
        // look up canonical name
        let family_name = self.family_name_for_single_font_family(family);
        self.local_families
            .families
            .get_mut(&family_name)
            .map(|font_templates| {
                if font_templates.templates.is_empty() {
                    for_each_variation(&family_name, |font_template| {
                        font_templates.add_template(font_template);
                    });
                }

                font_templates.find_for_descriptor(descriptor_to_match)
            })
            .unwrap_or_default()
    }

    #[satellite_macros::instrument(skip_all)]
    fn get_font_instance(
        &mut self,
        painter_id: PainterId,
        identifier: FontIdentifier,
        pt_size: Au,
        font_instance_options: FontInstanceOptions,
        font_instance_platform_options: FontInstancePlatformOptions,
        variations: Vec<FontVariation>,
    ) -> FontInstanceKey {
        self.fetch_font_keys_if_needed(painter_id);

        let paint_api = &self.paint_api;
        let webrender_fonts = &mut self.webrender_fonts;

        let font_key = *webrender_fonts
            .entry((identifier.clone(), painter_id))
            .or_insert_with(|| {
                let font_key = self
                    .free_font_keys
                    .get_mut(&painter_id)
                    .expect("We just filled the keys")
                    .pop()
                    .unwrap();
                let FontIdentifier::Local(local_font_identifier) = identifier else {
                    unreachable!("Should never have a web font in the system font service");
                };
                paint_api.add_system_font(font_key, local_font_identifier.native_font_handle());
                font_key
            });

        let entry_key = FontInstancesMapKey {
            font_key,
            pt_size,
            variations: variations.clone(),
            painter_id,
            font_instance_options,
            font_instance_platform_options,
        };
        *self.font_instances.entry(entry_key).or_insert_with(|| {
            let font_instance_key = self
                .free_font_instance_keys
                .get_mut(&painter_id)
                .expect("We just filled the keys")
                .pop()
                .unwrap();
            paint_api.add_font_instance(
                font_instance_key,
                font_key,
                pt_size.to_f32_px(),
                font_instance_options,
                font_instance_platform_options,
                variations,
            );
            font_instance_key
        })
    }

    pub(crate) fn family_name_for_single_font_family(
        &mut self,
        family: &SingleFontFamily,
    ) -> LowercaseFontFamilyName {
        let generic = match family {
            SingleFontFamily::FamilyName(family_name) => return family_name.name.clone().into(),
            SingleFontFamily::Generic(generic) => generic,
        };

        let resolved_font = match generic {
            GenericFontFamily::None => &self.generic_fonts.default,
            GenericFontFamily::Serif => &self.generic_fonts.serif,
            GenericFontFamily::SansSerif => &self.generic_fonts.sans_serif,
            GenericFontFamily::Monospace => &self.generic_fonts.monospace,
            GenericFontFamily::Cursive => &self.generic_fonts.cursive,
            GenericFontFamily::Fantasy => &self.generic_fonts.fantasy,
            GenericFontFamily::SystemUi => &self.generic_fonts.system_ui,
        };

        resolved_font
            .get_or_init(|| {
                // First check whether the font is set in the preferences.
                let family_name = match generic {
                    GenericFontFamily::None => pref!(fonts_default),
                    GenericFontFamily::Serif => pref!(fonts_serif),
                    GenericFontFamily::SansSerif => pref!(fonts_sans_serif),
                    GenericFontFamily::Monospace => pref!(fonts_monospace),
                    _ => String::new(),
                };

                if !family_name.is_empty() {
                    return family_name.into();
                }

                // Otherwise ask the platform for the default family for the generic font.
                default_system_generic_font_family(*generic)
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{LocalFontFaceLookup, spawn_local_font_face_index};
    use crate::base::generic_channel;

    /// Look up `name` in a new index of the installed faces, waiting until
    /// the answer is final, as `local()` does while loading.
    fn look_up_local_font_face(name: &str) -> LocalFontFaceLookup {
        let (requests, _index) =
            spawn_local_font_face_index().expect("could not start indexing local faces");
        let (sender, receiver) = generic_channel::channel().unwrap();
        requests.send((name.to_owned(), sender)).unwrap();
        drop(requests);
        receiver.recv().unwrap()
    }

    /// The family names of the face named `name`, or `None` if no installed
    /// face has that name.
    fn local_font_face_families(name: &str) -> Option<Vec<String>> {
        let lookup = look_up_local_font_face(name);
        assert!(lookup.complete, "{name:?}: a waited lookup must be final");
        lookup.face.map(|face| face.family_names)
    }

    #[test]
    fn unknown_local_font_face_names_find_nothing() {
        assert_eq!(local_font_face_families("No Such Face Name 7f3a"), None);
    }

    /// Faces every macOS installs, by their full names and PostScript names
    /// in another case.
    #[cfg(target_os = "macos")]
    #[test]
    fn local_font_faces_are_found_on_macos() {
        for name in ["HELVETICA BOLD", "helvetica-bold", "Helvetica"] {
            let families = local_font_face_families(name);
            assert!(
                families
                    .as_ref()
                    .is_some_and(|families| families.iter().any(|family| family == "Helvetica")),
                "{name:?}: {families:?}"
            );
        }
    }

    /// Faces every Windows installs, by their full names and PostScript names
    /// in another case.
    #[cfg(target_os = "windows")]
    #[test]
    fn local_font_faces_are_found_on_windows() {
        for name in ["ARIAL BOLD", "arial-boldmt", "Arial"] {
            let families = local_font_face_families(name);
            assert!(
                families
                    .as_ref()
                    .is_some_and(|families| families.iter().any(|family| family == "Arial")),
                "{name:?}: {families:?}"
            );
        }
    }
}
