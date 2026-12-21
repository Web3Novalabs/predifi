use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BridgeChain {
    Stellar,
    Ethereum,
    Polygon,
    Arbitrum,
    Solana,
    Base,
}

impl BridgeChain {
    pub fn from_name(name: &str) -> Result<Self, String> {
        match name.trim().to_ascii_lowercase().as_str() {
            "stellar" | "xlm" => Ok(Self::Stellar),
            "ethereum" | "eth" => Ok(Self::Ethereum),
            "polygon" | "matic" => Ok(Self::Polygon),
            "arbitrum" | "arb" => Ok(Self::Arbitrum),
            "solana" | "sol" => Ok(Self::Solana),
            "base" => Ok(Self::Base),
            _ => Err(format!("unsupported bridge chain: {name}")),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Stellar => "stellar",
            Self::Ethereum => "ethereum",
            Self::Polygon => "polygon",
            Self::Arbitrum => "arbitrum",
            Self::Solana => "solana",
            Self::Base => "base",
        }
    }

    pub fn is_supported(&self) -> bool {
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BridgeTransferStatus {
    Initiated,
    Locked,
    Minted,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketRecord {
    pub ticket_id: String,
    pub chain: BridgeChain,
    pub owner: String,
    pub token_uri: String,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeTransfer {
    pub transfer_id: String,
    pub ticket_id: String,
    pub source_chain: BridgeChain,
    pub destination_chain: BridgeChain,
    pub source_owner: String,
    pub destination_recipient: String,
    pub token_uri: String,
    pub status: BridgeTransferStatus,
    pub initiated_at_unix: u64,
    pub locked_at_unix: Option<u64>,
    pub minted_at_unix: Option<u64>,
    pub bridged_token_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgedTicket {
    pub bridged_token_id: String,
    pub source_chain: BridgeChain,
    pub destination_chain: BridgeChain,
    pub source_ticket_id: String,
    pub owner: String,
    pub token_uri: String,
    pub minted_at_unix: u64,
}

#[derive(Debug, Default)]
pub struct TicketBridge {
    transfers: HashMap<String, BridgeTransfer>,
    tickets: HashMap<(BridgeChain, String), TicketRecord>,
    bridged_tokens: HashMap<String, BridgedTicket>,
    next_transfer_id: u64,
}

impl TicketBridge {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_ticket(
        &mut self,
        chain: BridgeChain,
        ticket_id: &str,
        owner: &str,
        token_uri: &str,
    ) -> Result<TicketRecord, String> {
        register_ticket(self, chain, ticket_id, owner, token_uri)
    }

    pub fn initiate_bridge_transfer(
        &mut self,
        ticket_id: &str,
        source_chain: BridgeChain,
        destination_chain: BridgeChain,
        source_owner: &str,
        destination_recipient: &str,
        token_uri: &str,
        now_unix: u64,
    ) -> Result<BridgeTransfer, String> {
        initiate_bridge_transfer(
            self,
            ticket_id,
            source_chain,
            destination_chain,
            source_owner,
            destination_recipient,
            token_uri,
            now_unix,
        )
    }

    pub fn lock_source_token(
        &mut self,
        transfer_id: &str,
        now_unix: u64,
    ) -> Result<BridgeTransfer, String> {
        lock_source_token(self, transfer_id, now_unix)
    }

    pub fn mint_bridged_token(
        &mut self,
        transfer_id: &str,
        now_unix: u64,
    ) -> Result<BridgedTicket, String> {
        mint_bridged_token(self, transfer_id, now_unix)
    }

    pub fn get_transfer(&self, transfer_id: &str) -> Option<&BridgeTransfer> {
        self.transfers.get(transfer_id)
    }

    pub fn get_ticket(&self, chain: BridgeChain, ticket_id: &str) -> Option<&TicketRecord> {
        self.tickets.get(&(chain, ticket_id.to_string()))
    }

    pub fn get_bridged_ticket(&self, bridged_token_id: &str) -> Option<&BridgedTicket> {
        self.bridged_tokens.get(bridged_token_id)
    }
}

pub fn register_ticket(
    bridge: &mut TicketBridge,
    chain: BridgeChain,
    ticket_id: &str,
    owner: &str,
    token_uri: &str,
) -> Result<TicketRecord, String> {
    let ticket_id = ticket_id.trim();
    let owner = owner.trim();
    if ticket_id.is_empty() || owner.is_empty() {
        return Err("ticket_id and owner are required".to_string());
    }
    let key = (chain, ticket_id.to_string());
    if bridge.tickets.contains_key(&key) {
        return Err("ticket already registered on source chain".to_string());
    }
    let record = TicketRecord {
        ticket_id: ticket_id.to_string(),
        chain,
        owner: owner.to_string(),
        token_uri: token_uri.trim().to_string(),
        locked: false,
    };
    bridge.tickets.insert(key, record.clone());
    Ok(record)
}

pub fn initiate_bridge_transfer(
    bridge: &mut TicketBridge,
    ticket_id: &str,
    source_chain: BridgeChain,
    destination_chain: BridgeChain,
    source_owner: &str,
    destination_recipient: &str,
    token_uri: &str,
    now_unix: u64,
) -> Result<BridgeTransfer, String> {
    let ticket_id = ticket_id.trim();
    let source_owner = source_owner.trim();
    let destination_recipient = destination_recipient.trim();

    if ticket_id.is_empty() || source_owner.is_empty() || destination_recipient.is_empty() {
        return Err("ticket_id, source_owner and destination_recipient are required".to_string());
    }
    if source_chain == destination_chain {
        return Err("source and destination chains must differ".to_string());
    }
    if !source_chain.is_supported() || !destination_chain.is_supported() {
        return Err("unsupported bridge chain".to_string());
    }

    let source_key = (source_chain, ticket_id.to_string());
    if let Some(ticket) = bridge.tickets.get(&source_key) {
        if ticket.owner != source_owner {
            return Err("source owner does not own the ticket".to_string());
        }
        if ticket.locked {
            return Err("source ticket is already locked".to_string());
        }
    } else {
        bridge.tickets.insert(
            source_key,
            TicketRecord {
                ticket_id: ticket_id.to_string(),
                chain: source_chain,
                owner: source_owner.to_string(),
                token_uri: token_uri.trim().to_string(),
                locked: false,
            },
        );
    }

    let pending = bridge.transfers.values().any(|transfer| {
        transfer.ticket_id == ticket_id
            && transfer.source_chain == source_chain
            && matches!(
                transfer.status,
                BridgeTransferStatus::Initiated | BridgeTransferStatus::Locked
            )
    });
    if pending {
        return Err("ticket already has a pending bridge transfer".to_string());
    }

    bridge.next_transfer_id += 1;
    let transfer_id = format!(
        "bridge-{}-{}",
        source_chain.as_str(),
        bridge.next_transfer_id
    );
    let transfer = BridgeTransfer {
        transfer_id: transfer_id.clone(),
        ticket_id: ticket_id.to_string(),
        source_chain,
        destination_chain,
        source_owner: source_owner.to_string(),
        destination_recipient: destination_recipient.to_string(),
        token_uri: token_uri.trim().to_string(),
        status: BridgeTransferStatus::Initiated,
        initiated_at_unix: now_unix,
        locked_at_unix: None,
        minted_at_unix: None,
        bridged_token_id: None,
    };
    bridge.transfers.insert(transfer_id, transfer.clone());
    Ok(transfer)
}

pub fn lock_source_token(
    bridge: &mut TicketBridge,
    transfer_id: &str,
    now_unix: u64,
) -> Result<BridgeTransfer, String> {
    let mut transfer = bridge
        .transfers
        .get(transfer_id)
        .cloned()
        .ok_or_else(|| "bridge transfer not found".to_string())?;
    if transfer.status != BridgeTransferStatus::Initiated {
        return Err("bridge transfer is not awaiting source lock".to_string());
    }

    let source_key = (transfer.source_chain, transfer.ticket_id.clone());
    let ticket = bridge
        .tickets
        .get_mut(&source_key)
        .ok_or_else(|| "source ticket not found".to_string())?;
    if ticket.locked {
        return Err("source ticket is already locked".to_string());
    }
    if ticket.owner != transfer.source_owner {
        return Err("source owner does not own the ticket".to_string());
    }

    ticket.locked = true;
    transfer.status = BridgeTransferStatus::Locked;
    transfer.locked_at_unix = Some(now_unix);
    bridge
        .transfers
        .insert(transfer_id.to_string(), transfer.clone());
    Ok(transfer)
}

pub fn mint_bridged_token(
    bridge: &mut TicketBridge,
    transfer_id: &str,
    now_unix: u64,
) -> Result<BridgedTicket, String> {
    let mut transfer = bridge
        .transfers
        .get(transfer_id)
        .cloned()
        .ok_or_else(|| "bridge transfer not found".to_string())?;
    if transfer.status != BridgeTransferStatus::Locked {
        return Err("source token must be locked before minting".to_string());
    }

    let bridged_token_id = format!(
        "{}-{}-{}",
        transfer.destination_chain.as_str(),
        transfer.source_chain.as_str(),
        transfer.ticket_id
    );
    if bridge.bridged_tokens.contains_key(&bridged_token_id) {
        return Err("bridged token already minted".to_string());
    }

    let destination_key = (transfer.destination_chain, transfer.ticket_id.clone());
    if bridge.tickets.contains_key(&destination_key) {
        return Err("ticket already exists on destination chain".to_string());
    }

    let bridged = BridgedTicket {
        bridged_token_id: bridged_token_id.clone(),
        source_chain: transfer.source_chain,
        destination_chain: transfer.destination_chain,
        source_ticket_id: transfer.ticket_id.clone(),
        owner: transfer.destination_recipient.clone(),
        token_uri: transfer.token_uri.clone(),
        minted_at_unix: now_unix,
    };
    bridge
        .bridged_tokens
        .insert(bridged_token_id.clone(), bridged.clone());
    bridge.tickets.insert(
        destination_key,
        TicketRecord {
            ticket_id: transfer.ticket_id.clone(),
            chain: transfer.destination_chain,
            owner: transfer.destination_recipient.clone(),
            token_uri: transfer.token_uri.clone(),
            locked: false,
        },
    );

    transfer.status = BridgeTransferStatus::Minted;
    transfer.minted_at_unix = Some(now_unix);
    transfer.bridged_token_id = Some(bridged_token_id);
    bridge.transfers.insert(transfer_id.to_string(), transfer);
    Ok(bridged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridges_ticket_from_stellar_to_ethereum() {
        let mut bridge = TicketBridge::new();
        bridge
            .register_ticket(BridgeChain::Stellar, "tkt-42", "alice", "ipfs://ticket-42")
            .unwrap();

        let transfer = bridge
            .initiate_bridge_transfer(
                "tkt-42",
                BridgeChain::Stellar,
                BridgeChain::Ethereum,
                "alice",
                "0xbob",
                "ipfs://ticket-42",
                1_000,
            )
            .unwrap();
        assert_eq!(transfer.status, BridgeTransferStatus::Initiated);
        assert!(
            !bridge
                .get_ticket(BridgeChain::Stellar, "tkt-42")
                .unwrap()
                .locked
        );

        let locked = bridge
            .lock_source_token(&transfer.transfer_id, 1_010)
            .unwrap();
        assert_eq!(locked.status, BridgeTransferStatus::Locked);
        assert!(
            bridge
                .get_ticket(BridgeChain::Stellar, "tkt-42")
                .unwrap()
                .locked
        );

        let minted = bridge
            .mint_bridged_token(&transfer.transfer_id, 1_020)
            .unwrap();
        assert_eq!(minted.owner, "0xbob");
        assert_eq!(minted.destination_chain, BridgeChain::Ethereum);
        assert_eq!(
            bridge
                .get_ticket(BridgeChain::Ethereum, "tkt-42")
                .unwrap()
                .owner,
            "0xbob"
        );
        assert_eq!(
            bridge.get_transfer(&transfer.transfer_id).unwrap().status,
            BridgeTransferStatus::Minted
        );
        assert!(bridge
            .mint_bridged_token(&transfer.transfer_id, 1_030)
            .is_err());
    }

    #[test]
    fn enforces_bridge_validation_and_step_order() {
        let mut bridge = TicketBridge::new();
        bridge
            .register_ticket(BridgeChain::Stellar, "tkt-1", "alice", "ipfs://one")
            .unwrap();

        assert!(bridge
            .initiate_bridge_transfer(
                "tkt-1",
                BridgeChain::Stellar,
                BridgeChain::Stellar,
                "alice",
                "bob",
                "ipfs://one",
                1,
            )
            .is_err());
        assert!(bridge
            .initiate_bridge_transfer(
                "tkt-1",
                BridgeChain::Stellar,
                BridgeChain::Polygon,
                "mallory",
                "bob",
                "ipfs://one",
                1,
            )
            .is_err());
        assert!(BridgeChain::from_name("unknown-chain").is_err());
        assert_eq!(BridgeChain::from_name("SOL").unwrap(), BridgeChain::Solana);

        let transfer = bridge
            .initiate_bridge_transfer(
                "tkt-1",
                BridgeChain::Stellar,
                BridgeChain::Polygon,
                "alice",
                "bob",
                "ipfs://one",
                1,
            )
            .unwrap();
        assert!(bridge.mint_bridged_token(&transfer.transfer_id, 2).is_err());
        assert!(bridge
            .initiate_bridge_transfer(
                "tkt-1",
                BridgeChain::Stellar,
                BridgeChain::Solana,
                "alice",
                "carol",
                "ipfs://one",
                3,
            )
            .is_err());
    }
}
