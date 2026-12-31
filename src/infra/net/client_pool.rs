use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use reqwest::{Client, Proxy};
use soundcloud_rs::{DEFAULT_USER_AGENT, HTTP_CONNECT_TIMEOUT, HTTP_READ_TIMEOUT};

use crate::{infra::MutexExt, providers::ProviderError};

#[derive(Default, Clone)]
pub struct HttpClientPool {
    clients: Arc<Mutex<HashMap<Option<String>, Client>>>,
}

impl HttpClientPool {
    pub fn get_or_create(&self, proxy: Option<String>) -> Result<Client, ProviderError> {
        let mut clients = self.clients.lock_unpoisoned();
        if let Some(client) = clients.get(&proxy) {
            return Ok(client.clone());
        }

        let client = Self::build_client(proxy.as_deref())?;
        clients.insert(proxy, client.clone());
        Ok(client)
    }

    fn build_client(proxy: Option<&str>) -> Result<Client, ProviderError> {
        let mut builder = Client::builder()
            .user_agent(DEFAULT_USER_AGENT)
            .connect_timeout(HTTP_CONNECT_TIMEOUT)
            .read_timeout(HTTP_READ_TIMEOUT);

        if let Some(url) = proxy {
            let parsed = Proxy::all(url)
                .map_err(|err| ProviderError::InvalidProxy(format!("{url}: {err}")))?;
            builder = builder.proxy(parsed);
        }

        builder.build().map_err(|err| match proxy {
            Some(url) => ProviderError::InvalidProxy(format!("{url}: {err}")),
            None => ProviderError::Network(err),
        })
    }
}
