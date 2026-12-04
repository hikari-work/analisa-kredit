use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};

#[derive(Debug, Default, Deserialize)]
pub struct PageParams {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

pub struct Page {
    pub page: i64,
    pub per_page: i64,
    pub offset: i64,
}

impl PageParams {
    pub fn resolve(&self) -> ApiResult<Page> {
        let page = self.page.unwrap_or(1);
        let per_page = self.per_page.unwrap_or(25);
        if page < 1 {
            return Err(ApiError::validation("page minimal 1.").field("page", "minimal 1"));
        }
        if !(1..=200).contains(&per_page) {
            return Err(
                ApiError::validation("per_page harus 1..200.").field("per_page", "harus 1..200")
            );
        }
        Ok(Page {
            page,
            per_page,
            offset: (page - 1) * per_page,
        })
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct LimitParams {
    pub limit: Option<i64>,
}

impl LimitParams {
    pub fn resolve(&self, default: i64) -> ApiResult<i64> {
        let n = self.limit.unwrap_or(default);
        if !(1..=50).contains(&n) {
            return Err(ApiError::validation("limit harus 1..50.").field("limit", "harus 1..50"));
        }
        Ok(n)
    }
}

#[derive(Debug, Serialize)]
pub struct List<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
}

impl<T> List<T> {
    pub fn new(items: Vec<T>, total: i64, p: &Page) -> Self {
        Self {
            items,
            total,
            page: p.page,
            per_page: p.per_page,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Items<T> {
    pub items: Vec<T>,
}

impl<T> Items<T> {
    pub fn new(items: Vec<T>) -> Self {
        Self { items }
    }
}
