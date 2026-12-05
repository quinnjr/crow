/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[cfg(feature = "subtlecrypto")]
use crate::script::dom::GlobalScope;
#[cfg(feature = "subtlecrypto")]
use crate::script::tasks::task::TaskOnce;
#[cfg(feature = "subtlecrypto")]
use crate::script_webcrypto::traits::WebCryptoGlobalTrait;

pub(crate) mod crypto {
    pub(crate) type Crypto = crate::script_webcrypto::crypto::Crypto<crate::script::DomTypeHolder>;
}
#[cfg(feature = "subtlecrypto")]
pub(crate) mod cryptokey {
    pub(crate) type CryptoKey =
        crate::script_webcrypto::cryptokey::CryptoKey<crate::script::DomTypeHolder>;
}
#[cfg(feature = "subtlecrypto")]
pub(crate) mod subtlecrypto {
    pub(crate) type SubtleCrypto =
        crate::script_webcrypto::subtlecrypto::SubtleCrypto<crate::script::DomTypeHolder>;
}

#[cfg(feature = "subtlecrypto")]
impl WebCryptoGlobalTrait<crate::script::DomTypeHolder> for GlobalScope {
    fn queue_crypto_task_source(&self, task: impl TaskOnce + 'static) {
        self.task_manager().crypto_task_source().queue(task);
    }

    fn queue_dom_manipulation_task_source(&self, task: impl TaskOnce + 'static) {
        self.task_manager()
            .dom_manipulation_task_source()
            .queue(task);
    }
}
