use core::fmt;

use esp_idf_svc::nvs::{EspDefaultNvs, EspDefaultNvsPartition, EspNvs};

const DEFAULT_NAMESPACE: &str = "kariaji";

pub struct StorageService {
    nvs: EspDefaultNvs,
}

impl fmt::Debug for StorageService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StorageService").finish_non_exhaustive()
    }
}

#[allow(dead_code)]
impl StorageService {
    pub fn new(partition: EspDefaultNvsPartition) -> anyhow::Result<Self> {
        Self::with_namespace(partition, DEFAULT_NAMESPACE)
    }

    pub fn with_namespace(
        partition: EspDefaultNvsPartition,
        namespace: &str,
    ) -> anyhow::Result<Self> {
        let nvs = EspNvs::new(partition, namespace, true)?;
        Ok(Self { nvs })
    }

    pub fn set_str(&self, key: &str, value: &str) -> anyhow::Result<()> {
        self.nvs.set_str(key, value)?;
        Ok(())
    }

    pub fn get_str<'a>(&self, key: &str, buf: &'a mut [u8]) -> anyhow::Result<Option<&'a str>> {
        Ok(self.nvs.get_str(key, buf)?)
    }

    pub fn get_string(&self, key: &str) -> anyhow::Result<Option<String>> {
        let Some(len) = self.nvs.str_len(key)? else {
            return Ok(None);
        };
        let mut buf = vec![0u8; len];
        Ok(self.nvs.get_str(key, &mut buf)?.map(str::to_owned))
    }

    pub fn remove(&self, key: &str) -> anyhow::Result<bool> {
        Ok(self.nvs.remove(key)?)
    }

    pub fn nvs(&self) -> &EspDefaultNvs {
        &self.nvs
    }
}
