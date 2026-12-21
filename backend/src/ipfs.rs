use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::fs;
use tracing::{error, info, warn};

/// IPFS service configuration.
#[derive(Debug, Clone)]
pub struct IPFSServiceConfig {
    /// Service name.
    pub name: String,
    /// API endpoint URL.
    pub endpoint: String,
    /// API key (if required).
    pub api_key: Option<String>,
    /// API secret (if required).
    pub api_secret: Option<String>,
    /// Whether this service is active.
    pub active: bool,
    /// Priority (lower = higher priority).
    pub priority: usize,
}

/// Pin request payload.
#[derive(Debug, Clone)]
pub struct PinRequest {
    /// Path to the file to pin.
    pub file_path: String,
    /// Optional metadata.
    pub metadata: Option<PinMetadata>,
}

/// Pin metadata.
#[derive(Debug, Clone, Default)]
pub struct PinMetadata {
    /// Name of the pinned content.
    pub name: Option<String>,
    /// Description of the pinned content.
    pub description: Option<String>,
    /// Tags for the content.
    pub tags: Vec<String>,
    /// Custom pin settings.
    pub custom_pin: Option<CustomPinSettings>,
}

/// Custom pin settings.
#[derive(Debug, Clone)]
pub struct CustomPinSettings {
    /// Replication factor (number of copies to maintain).
    pub replication: usize,
    /// Whether to pin to public gateways.
    pub public: bool,
}

/// Pin response from IPFS service.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinResponse {
    /// Content Identifier (CID).
    pub cid: String,
    /// Pin status.
    pub status: PinStatus,
    /// Service that performed the pinning.
    pub service: String,
    /// Timestamp when pinning started.
    pub timestamp: i64,
    /// Optional metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<PinMetadata>,
}

/// Pin status enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PinStatus {
    /// Content is pinned.
    Pinned,
    /// Content is being pinned.
    Pinning,
    /// Pinning failed.
    Failed,
    /// Content not found.
    NotFound,
}

/// Pin status check response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinStatusResponse {
    /// Content Identifier (CID).
    pub cid: String,
    /// Current status.
    pub status: PinStatus,
    /// Services where content is pinned.
    pub services: Vec<PinServiceStatus>,
    /// Whether content is fully pinned.
    pub fully_pinned: bool,
    /// When status was last verified.
    pub verified_at: i64,
}

/// Service-specific pin status.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinServiceStatus {
    /// Service name.
    pub name: String,
    /// Status on this service.
    pub status: PinStatus,
    /// Last checked timestamp.
    pub last_checked: i64,
}

/// Migration request.
#[derive(Debug, Clone)]
pub struct MigrationRequest {
    /// Source URL.
    pub source_url: String,
    /// Target services.
    pub target_services: Option<Vec<String>>,
}

/// Migration result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationResult {
    /// Original URL.
    pub source_url: String,
    /// New IPFS CID.
    pub new_cid: Option<String>,
    /// Whether migration succeeded.
    pub success: bool,
    /// Services where content was pinned.
    pub pinned_to: Vec<String>,
    /// Error message if failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// IPFS pinning manager trait.
#[async_trait]
pub trait IPFSPinningManager: Send + Sync {
    /// Pin content to IPFS with automatic failover.
    async fn pin_to_ipfs(&self, request: &PinRequest) -> Result<PinResponse, IPFSError>;

    /// Verify pin status across all services.
    async fn verify_pin_status(&self, cid: &str) -> Result<PinStatusResponse, IPFSError>;

    /// Migrate unpinned assets to IPFS.
    async fn migrate_unpinned_assets(&self, requests: &[MigrationRequest]) -> Vec<MigrationResult>;

    /// Get the active services list.
    fn get_active_services(&self) -> Vec<&IPFSServiceConfig>;

    /// Register a new pinning service.
    fn register_service(&mut self, service: IPFSServiceConfig);
}

/// IPFS error types.
#[derive(Debug, thiserror::Error)]
pub enum IPFSError {
    #[error("Service not found: {0}")]
    ServiceNotFound(String),

    #[error("API error: {0}")]
    ApiError(String),

    #[error("Network error: {0}")]
    NetworkError(#[from] reqwest::Error),

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),

    #[error("Timeout")]
    Timeout,

    #[error("All services failed")]
    AllServicesFailed,
}

/// Default implementation of IPFS pinning manager.
pub struct DefaultIPFSPinningManager {
    services: Vec<IPFSServiceConfig>,
    client: Client,
}

impl DefaultIPFSPinningManager {
    /// Create a new IPFS pinning manager.
    pub fn new(services: Vec<IPFSServiceConfig>) -> Self {
        let client = Client::new();
        Self { services, client }
    }

    /// Get active services sorted by priority.
    fn get_active_services_sorted(&self) -> Vec<&IPFSServiceConfig> {
        let mut services: Vec<_> = self.services.iter().filter(|s| s.active).collect();
        services.sort_by(|a, b| a.priority.cmp(&b.priority));
        services
    }

    /// Try to pin to a specific service.
    async fn pin_to_service(
        &self,
        service: &IPFSServiceConfig,
        request: &PinRequest,
    ) -> Result<PinResponse, IPFSError> {
        match service.name.as_str() {
            "pinata" => self.pin_to_pinata(service, request).await,
            "infura" => self.pin_to_infura(service, request).await,
            "nftstorage" => self.pin_to_nftstorage(service, request).await,
            "web3storage" => self.pin_to_web3storage(service, request).await,
            _ => Err(IPFSError::ServiceNotFound(service.name.clone())),
        }
    }

    /// Pin to Pinata service.
    async fn pin_to_pinata(
        &self,
        service: &IPFSServiceConfig,
        request: &PinRequest,
    ) -> Result<PinResponse, IPFSError> {
        let file_content = fs::read(&request.file_path).await?;
        let file_size = file_content.len();

        let api_key = service.api_key.as_ref().ok_or_else(|| {
            IPFSError::ApiError("Pinata API key not configured".to_string())
        })?;
        let api_secret = service.api_secret.as_ref().ok_or_else(|| {
            IPFSError::ApiError("Pinata API secret not configured".to_string())
        })?;

        // Build multipart form data
        let form = reqwest::multipart::Form::new()
            .part(
                "file",
                reqwest::multipart::Part::bytes(file_content)
                    .file_name("file")
                    .mime_str("application/octet-stream")?,
            );

        let mut builder = self
            .client
            .post(format!("{}/pinning/pinFileToIPFS", service.endpoint))
            .header("pinata_api_key", api_key)
            .header("pinata_secret_api_key", api_secret)
            .multipart(form);

        // Add metadata if present
        if let Some(metadata) = &request.metadata {
            if let Some(name) = &metadata.name {
                builder = builder
                    .form()
                    .part("pinataMetadata", reqwest::multipart::Part::string(name.clone()));
            }
        }

        let response = builder.send().await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(IPFSError::ApiError(format!(
                "Pinata API error: {} - {}",
                response.status(),
                error_text
            )));
        }

        let body: serde_json::Value = response.json().await?;
        let cid = body["IpfsHash"]
            .as_str()
            .ok_or_else(|| IPFSError::ApiError("Missing IpfsHash in response".to_string()))?;

        info!(service = %service.name, cid = %cid, "Successfully pinned to Pinata");

        Ok(PinResponse {
            cid: cid.to_string(),
            status: PinStatus::Pinned,
            service: service.name.clone(),
            timestamp: chrono::Utc::now().timestamp(),
            metadata: request.metadata.clone(),
        })
    }

    /// Pin to Infura service.
    async fn pin_to_infura(
        &self,
        service: &IPFSServiceConfig,
        request: &PinRequest,
    ) -> Result<PinResponse, IPFSError> {
        let file_content = fs::read(&request.file_path).await?;

        let project_id = service.api_key.as_ref().ok_or_else(|| {
            IPFSError::ApiError("Infura project ID not configured".to_string())
        })?;
        let project_secret = service.api_secret.as_ref().ok_or_else(|| {
            IPFSError::ApiError("Infura project secret not configured".to_string())
        })?;

        let auth_header = format!("Basic {}", base64::encode(format!("{}:{}", project_id, project_secret)));

        let response = self
            .client
            .post(format!("{}/api/v0/add", service.endpoint))
            .header("Authorization", &auth_header)
            .body(file_content)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(IPFSError::ApiError(format!(
                "Infura API error: {} - {}",
                response.status(),
                error_text
            )));
        }

        let text = response.text().await?;
        // Infura returns JSON in format: {"Name":"...","Hash":"...","Size":"..."}
        let data: serde_json::Value = serde_json::from_str(&text)
            .map_err(|_| IPFSError::ApiError("Invalid Infura response".to_string()))?;

        let cid = data["Hash"]
            .as_str()
            .ok_or_else(|| IPFSError::ApiError("Missing Hash in response".to_string()))?;

        info!(service = %service.name, cid = %cid, "Successfully pinned to Infura");

        Ok(PinResponse {
            cid: cid.to_string(),
            status: PinStatus::Pinned,
            service: service.name.clone(),
            timestamp: chrono::Utc::now().timestamp(),
            metadata: request.metadata.clone(),
        })
    }

    /// Pin to NFT.Storage service.
    async fn pin_to_nftstorage(
        &self,
        service: &IPFSServiceConfig,
        request: &PinRequest,
    ) -> Result<PinResponse, IPFSError> {
        let file_content = fs::read(&request.file_path).await?;

        let api_key = service.api_key.as_ref().ok_or_else(|| {
            IPFSError::ApiError("NFT.Storage API key not configured".to_string())
        })?;

        let response = self
            .client
            .post(format!("{}/upload", service.endpoint))
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/octet-stream")
            .body(file_content)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(IPFSError::ApiError(format!(
                "NFT.Storage API error: {} - {}",
                response.status(),
                error_text
            )));
        }

        let body: serde_json::Value = response.json().await?;
        let cid = body["value"]
            .get("cid")
            .and_then(|c| c.as_str())
            .ok_or_else(|| IPFSError::ApiError("Missing cid in response".to_string()))?;

        info!(service = %service.name, cid = %cid, "Successfully pinned to NFT.Storage");

        Ok(PinResponse {
            cid: cid.to_string(),
            status: PinStatus::Pinned,
            service: service.name.clone(),
            timestamp: chrono::Utc::now().timestamp(),
            metadata: request.metadata.clone(),
        })
    }

    /// Pin to Web3.Storage service.
    async fn pin_to_web3storage(
        &self,
        service: &IPFSServiceConfig,
        request: &PinRequest,
    ) -> Result<PinResponse, IPFSError> {
        let file_content = fs::read(&request.file_path).await?;

        let api_key = service.api_key.as_ref().ok_or_else(|| {
            IPFSError::ApiError("Web3.Storage API key not configured".to_string())
        })?;

        let response = self
            .client
            .post(format!("{}/api/v0/car", service.endpoint))
            .header("Authorization", format!("Bearer {}", api_key))
            .body(file_content)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(IPFSError::ApiError(format!(
                "Web3.Storage API error: {} - {}",
                response.status(),
                error_text
            )));
        }

        let body: serde_json::Value = response.json().await?;
        let cid = body["cid"]
            .as_str()
            .ok_or_else(|| IPFSError::ApiError("Missing cid in response".to_string()))?;

        info!(service = %service.name, cid = %cid, "Successfully pinned to Web3.Storage");

        Ok(PinResponse {
            cid: cid.to_string(),
            status: PinStatus::Pinned,
            service: service.name.clone(),
            timestamp: chrono::Utc::now().timestamp(),
            metadata: request.metadata.clone(),
        })
    }
}

#[async_trait]
impl IPFSPinningManager for DefaultIPFSPinningManager {
    async fn pin_to_ipfs(&self, request: &PinRequest) -> Result<PinResponse, IPFSError> {
        let services = self.get_active_services_sorted();

        if services.is_empty() {
            return Err(IPFSError::ApiError("No active IPFS services configured".to_string()));
        }

        let mut last_error: Option<IPFSError> = None;

        for service in services {
            match self.pin_to_service(service, request).await {
                Ok(response) => return Ok(response),
                Err(e) => {
                    warn!(service = %service.name, error = %e, "Failed to pin to service");
                    last_error = Some(e);
                }
            }
        }

        Err(last_error.unwrap_or(IPFSError::AllServicesFailed))
    }

    async fn verify_pin_status(&self, cid: &str) -> Result<PinStatusResponse, IPFSError> {
        let mut services_status = Vec::new();
        let mut all_pinned = true;
        let now = chrono::Utc::now().timestamp();

        for service in self.get_active_services_sorted() {
            let status = match service.name.as_str() {
                "pinata" => self.check_pinata_status(service, cid).await,
                "infura" => self.check_infura_status(service, cid).await,
                _ => Ok(PinStatus::Pinned),
            };

            match status {
                Ok(status) => {
                    services_status.push(PinServiceStatus {
                        name: service.name.clone(),
                        status,
                        last_checked: now,
                    });

                    if status != PinStatus::Pinned {
                        all_pinned = false;
                    }
                }
                Err(e) => {
                    warn!(service = %service.name, cid = %cid, error = %e, "Failed to check status");
                    services_status.push(PinServiceStatus {
                        name: service.name.clone(),
                        status: PinStatus::Failed,
                        last_checked: now,
                    });
                    all_pinned = false;
                }
            }
        }

        let status = if all_pinned {
            PinStatus::Pinned
        } else {
            PinStatus::Pinning
        };

        Ok(PinStatusResponse {
            cid: cid.to_string(),
            status,
            services: services_status,
            fully_pinned: all_pinned,
            verified_at: now,
        })
    }

    async fn migrate_unpinned_assets(&self, requests: &[MigrationRequest]) -> Vec<MigrationResult> {
        let mut results = Vec::new();

        for request in requests {
            let source_url = request.source_url.clone();
            let target_services = request.target_services.clone();

            match self.fetch_and_pin(&source_url, target_services).await {
                Ok(result) => results.push(result),
                Err(e) => {
                    results.push(MigrationResult {
                        source_url,
                        new_cid: None,
                        success: false,
                        pinned_to: Vec::new(),
                        error: Some(e.to_string()),
                    });
                }
            }
        }

        results
    }

    fn get_active_services(&self) -> Vec<&IPFSServiceConfig> {
        self.get_active_services_sorted()
    }

    fn register_service(&mut self, service: IPFSServiceConfig) {
        self.services.push(service);
    }
}

impl DefaultIPFSPinningManager {
    /// Check pin status on Pinata.
    async fn check_pinata_status(&self, service: &IPFSServiceConfig, cid: &str) -> Result<PinStatus, IPFSError> {
        let api_key = service.api_key.as_ref().ok_or_else(|| {
            IPFSError::ApiError("Pinata API key not configured".to_string())
        })?;
        let api_secret = service.api_secret.as_ref().ok_or_else(|| {
            IPFSError::ApiError("Pinata API secret not configured".to_string())
        })?;

        let response = self
            .client
            .get(format!("{}/pinning/pins?cid={}", service.endpoint, cid))
            .header("pinata_api_key", api_key)
            .header("pinata_secret_api_key", api_secret)
            .send()
            .await?;

        if !response.status().is_success() {
            return Ok(PinStatus::Failed);
        }

        let body: serde_json::Value = response.json().await?;
        let rows = body["rows"].as_array().unwrap_or(&Vec::new());

        if rows.is_empty() {
            Ok(PinStatus::NotFound)
        } else {
            Ok(PinStatus::Pinned)
        }
    }

    /// Check pin status on Infura.
    async fn check_infura_status(&self, service: &IPFSServiceConfig, cid: &str) -> Result<PinStatus, IPFSError> {
        let project_id = service.api_key.as_ref().ok_or_else(|| {
            IPFSError::ApiError("Infura project ID not configured".to_string())
        })?;
        let project_secret = service.api_secret.as_ref().ok_or_else(|| {
            IPFSError::ApiError("Infura project secret not configured".to_string())
        })?;

        let auth_header = format!("Basic {}", base64::encode(format!("{}:{}", project_id, project_secret)));

        let response = self
            .client
            .post(format!("{}/api/v0/pin/ls?arg={}", service.endpoint, cid))
            .header("Authorization", &auth_header)
            .send()
            .await?;

        if !response.status().is_success() {
            return Ok(PinStatus::Failed);
        }

        Ok(PinStatus::Pinned)
    }

    /// Fetch content from URL and pin it.
    async fn fetch_and_pin(
        &self,
        source_url: &str,
        target_services: Option<Vec<String>>,
    ) -> Result<MigrationResult, IPFSError> {
        // Fetch content
        let response = self.client.get(source_url).send().await?;

        if !response.status().is_success() {
            return Err(IPFSError::ApiError(format!(
                "Failed to fetch source: {}",
                response.status()
            )));
        }

        let bytes = response.bytes().await?;

        // Determine target services
        let services_to_use = if let Some(services) = target_services {
            self.services
                .iter()
                .filter(|s| services.contains(&s.name) && s.active)
                .collect::<Vec<_>>()
        } else {
            self.get_active_services_sorted()
        };

        if services_to_use.is_empty() {
            return Err(IPFSError::ApiError("No valid target services".to_string()));
        }

        // Pin to services
        let mut pinned_to = Vec::new();
        let mut cid: Option<String> = None;

        for service in services_to_use {
            // Create a temporary file for pinning
            let temp_path = format!("/tmp/ipfs_migrate_{}", chrono::Utc::now().timestamp_nanos());
            fs::write(&temp_path, &bytes).await.map_err(|e| {
                error!(service = %service.name, error = %e, "Failed to write temp file");
                e
            })?;

            let request = PinRequest {
                file_path: temp_path.clone(),
                metadata: None,
            };

            match self.pin_to_service(service, &request).await {
                Ok(response) => {
                    if cid.is_none() {
                        cid = Some(response.cid.clone());
                    }
                    pinned_to.push(service.name.clone());
                }
                Err(e) => {
                    warn!(service = %service.name, error = %e, "Failed to pin");
                }
            }

            // Clean up temp file
            let _ = fs::remove_file(&temp_path).await;
        }

        let success = !pinned_to.is_empty();

        Ok(MigrationResult {
            source_url: source_url.to_string(),
            new_cid: cid,
            success,
            pinned_to,
            error: None,
        })
    }
}

/// Builder for creating IPFS pinning manager.
pub struct IPFSPinningManagerBuilder {
    services: Vec<IPFSServiceConfig>,
}

impl IPFSPinningManagerBuilder {
    /// Create a new builder.
    pub fn new() -> Self {
        Self { services: Vec::new() }
    }

    /// Add a Pinata service.
    pub fn with_pinata(mut self, api_key: String, api_secret: String) -> Self {
        self.services.push(IPFSServiceConfig {
            name: "pinata".to_string(),
            endpoint: "https://api.pinata.cloud".to_string(),
            api_key: Some(api_key),
            api_secret: Some(api_secret),
            active: true,
            priority: 1,
        });
        self
    }

    /// Add an Infura service.
    pub fn with_infura(mut self, project_id: String, project_secret: String) -> Self {
        self.services.push(IPFSServiceConfig {
            name: "infura".to_string(),
            endpoint: "https://ipfs.infura.io".to_string(),
            api_key: Some(project_id),
            api_secret: Some(project_secret),
            active: true,
            priority: 2,
        });
        self
    }

    /// Add an NFT.Storage service.
    pub fn with_nftstorage(mut self, api_key: String) -> Self {
        self.services.push(IPFSServiceConfig {
            name: "nftstorage".to_string(),
            endpoint: "https://api.nft.storage".to_string(),
            api_key: Some(api_key),
            api_secret: None,
            active: true,
            priority: 3,
        });
        self
    }

    /// Add a Web3.Storage service.
    pub fn with_web3storage(mut self, api_key: String) -> Self {
        self.services.push(IPFSServiceConfig {
            name: "web3storage".to_string(),
            endpoint: "https://api.web3.storage".to_string(),
            api_key: Some(api_key),
            api_secret: None,
            active: true,
            priority: 4,
        });
        self
    }

    /// Add a custom service.
    pub fn with_service(mut self, service: IPFSServiceConfig) -> Self {
        self.services.push(service);
        self
    }

    /// Build the IPFS pinning manager.
    pub fn build(self) -> DefaultIPFSPinningManager {
        DefaultIPFSPinningManager::new(self.services)
    }
}

/// Default IPFS gateways for content access.
pub const DEFAULT_GATEWAYS: &[&str] = &[
    "https://cloudflare-ipfs.com/ipfs",
    "https://ipfs.io/ipfs",
    "https://gateway.pinata.cloud/ipfs",
    "https://w3s.link/ipfs",
];

/// Get IPFS gateway URL for a CID.
pub fn get_gateway_url(cid: &str, gateway: Option<&str>) -> String {
    let gateway = gateway.unwrap_or(DEFAULT_GATEWAYS[0]);
    format!("{}/{}", gateway, cid)
}

/// Check if a CID is valid.
pub fn is_valid_cid(cid: &str) -> bool {
    cid.starts_with("Qm") && cid.len() >= 46 || cid.starts_with("baf")
}

/// Extract CID from URL.
pub fn extract_cid_from_url(url: &str) -> Option<String> {
    let parts: Vec<&str> = url.split('/').collect();
    for part in parts.iter().rev() {
        if is_valid_cid(part) {
            return Some(part.to_string());
        }
    }
    if is_valid_cid(url) {
        return Some(url.to_string());
    }
    None
}