use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use reqwest::{Client, Proxy};
use soundcloud_rs::{DEFAULT_USER_AGENT, HTTP_CONNECT_TIMEOUT, HTTP_READ_TIMEOUT};

use crate::infra::MutexExt;

#[derive(Default, Clone)]
pub struct HttpClientPool {
    clients: Arc<Mutex<HashMap<Option<String>, Client>>>,
}

impl HttpClientPool {
    pub fn get_or_create(&self, proxy: Option<String>) -> Client {
        self.clients
            .lock_unpoisoned()
            .entry(proxy)
            .or_insert_with_key(|p| Self::build_client(p.as_deref()))
            .clone()
    }

    fn build_client(proxy: Option<&str>) -> Client {
        let mut builder = Client::builder()
            .user_agent(DEFAULT_USER_AGENT)
            .connect_timeout(HTTP_CONNECT_TIMEOUT)
            .read_timeout(HTTP_READ_TIMEOUT);

        if let Some(url) = proxy
            && let Ok(p) = Proxy::all(url)
        {
            builder = builder.proxy(p);
        }

        builder.build().unwrap_or_default()
    }
}
