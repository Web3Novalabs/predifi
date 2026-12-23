# Chat Moderation System

## Overview

The Chat Moderation System provides real-time moderation controls for livestream event chats. It enables event organizers to maintain a safe and welcoming environment by offering tools to manage disruptive users and inappropriate content.

## Features

### 1. User Banning
Ban users from participating in pool chat. Bans can be:
- **Permanent**: User is permanently banned from the pool's chat
- **Temporary**: User is banned for a specified duration

**API Endpoint:**
```
POST /api/v1/pools/{pool_id}/moderation/ban
Content-Type: application/json

{
  "user_address": "0x123...",
  "reason": "Spam and harassment",
  "duration_minutes": null  // null for permanent
}
```

**Response:**
```json
{
  "success": true,
  "data": {
    "user_address": "0x123...",
    "pool_id": 1,
    "banned_at": "2026-12-23T10:00:00Z",
    "duration_minutes": null
  }
}
```

### 2. User Muting
Temporarily silence users without permanently banning them. Useful for:
- Temporary rule violations
- Cool-down periods
- Warning before ban

**API Endpoint:**
```
POST /api/v1/pools/{pool_id}/moderation/mute
Content-Type: application/json

{
  "user_address": "0x123...",
  "duration_minutes": 5
}
```

**Response:**
```json
{
  "success": true,
  "data": {
    "user_address": "0x123...",
    "pool_id": 1,
    "muted_at": "2026-12-23T10:00:00Z",
    "duration_minutes": 5
  }
}
```

### 3. Slow Mode
Rate-limit messages in a pool to reduce spam and bot activity. When enabled:
- Users must wait N seconds between consecutive messages
- Prevents rapid message flooding
- Useful during high-traffic events

**API Endpoint:**
```
POST /api/v1/pools/{pool_id}/moderation/slow-mode
Content-Type: application/json

{
  "enabled": true,
  "seconds_between_messages": 5
}
```

**Response:**
```json
{
  "success": true,
  "data": {
    "pool_id": 1,
    "enabled": true,
    "seconds_between_messages": 5,
    "configured_at": "2026-12-23T10:00:00Z"
  }
}
```

### 4. Word Filters
Automatically filter or replace inappropriate words in messages:
- Case-sensitive or case-insensitive matching
- Custom replacement text (e.g., "***" or "[filtered]")
- Multiple filters per pool
- Enable/disable filters without deletion

**API Endpoint:**
```
POST /api/v1/pools/{pool_id}/moderation/word-filters
Content-Type: application/json

{
  "pattern": "badword",
  "replacement": "****",
  "case_sensitive": false
}
```

**Response:**
```json
{
  "success": true,
  "data": {
    "filter_id": "550e8400-e29b-41d4-a716-446655440000",
    "pool_id": 1,
    "pattern": "badword",
    "replacement": "****",
    "case_sensitive": false,
    "created_at": "2026-12-23T10:00:00Z"
  }
}
```

### 5. Message Moderation
Check if a message would be allowed and get the moderated version:

**API Endpoint:**
```
POST /api/v1/pools/{pool_id}/moderation/moderate-message
Content-Type: application/json

{
  "user_address": "0x123...",
  "message": "This is a badword message"
}
```

**Response:**
```json
{
  "success": true,
  "data": {
    "allowed": true,
    "moderated_text": "This is a **** message",
    "filtered_words": ["badword"],
    "reason": null,
    "user_address": "0x123...",
    "pool_id": 1
  }
}
```

**Blocked Message Example:**
```json
{
  "success": true,
  "data": {
    "allowed": false,
    "moderated_text": "",
    "filtered_words": [],
    "reason": "User is banned from chat",
    "user_address": "0x456...",
    "pool_id": 1
  }
}
```

### 6. Moderation Logs
Access audit trail of all moderation actions:

**API Endpoint:**
```
GET /api/v1/pools/{pool_id}/moderation/logs
```

**Response:**
```json
{
  "success": true,
  "data": {
    "pool_id": 1,
    "logs": [
      {
        "id": "550e8400-e29b-41d4-a716-446655440000",
        "pool_id": 1,
        "moderator_address": "0xmod...",
        "action": "Ban",
        "target_user": "0x123...",
        "details": "Ban reason: Spam",
        "timestamp": "2026-12-23T10:00:00Z"
      }
    ],
    "count": 1
  }
}
```

## API Reference

### Ban Management

#### Ban a User
```
POST /api/v1/pools/{pool_id}/moderation/ban
```
**Body:**
```json
{
  "user_address": "string",
  "reason": "string",
  "duration_minutes": "integer or null"
}
```

#### Unban a User
```
DELETE /api/v1/pools/{pool_id}/moderation/ban/{user_address}
```

#### Get Banned Users
```
GET /api/v1/pools/{pool_id}/moderation/banned-users
```

### Mute Management

#### Mute a User
```
POST /api/v1/pools/{pool_id}/moderation/mute
```
**Body:**
```json
{
  "user_address": "string",
  "duration_minutes": "integer or null"
}
```

#### Unmute a User
```
DELETE /api/v1/pools/{pool_id}/moderation/mute/{user_address}
```

#### Get Muted Users
```
GET /api/v1/pools/{pool_id}/moderation/muted-users
```

### Slow Mode

#### Set Slow Mode
```
POST /api/v1/pools/{pool_id}/moderation/slow-mode
```
**Body:**
```json
{
  "enabled": "boolean",
  "seconds_between_messages": "integer"
}
```

#### Get Slow Mode Config
```
GET /api/v1/pools/{pool_id}/moderation/slow-mode
```

### Word Filters

#### Add Word Filter
```
POST /api/v1/pools/{pool_id}/moderation/word-filters
```
**Body:**
```json
{
  "pattern": "string",
  "replacement": "string",
  "case_sensitive": "boolean"
}
```

#### Get Word Filters
```
GET /api/v1/pools/{pool_id}/moderation/word-filters
```

#### Remove Word Filter
```
DELETE /api/v1/pools/{pool_id}/moderation/word-filters/{filter_id}
```

### Message Moderation

#### Moderate a Message
```
POST /api/v1/pools/{pool_id}/moderation/moderate-message
```
**Body:**
```json
{
  "user_address": "string",
  "message": "string"
}
```

### Moderation Logs

#### Get Moderation Logs
```
GET /api/v1/pools/{pool_id}/moderation/logs?limit=100
```

## Implementation Details

### Core Components

1. **ChatModerationManager** (`chat_moderation.rs`)
   - In-memory state management for active moderation rules
   - Handles bans, mutes, slow mode, and word filters
   - Supports message moderation with filtering
   - Maintains audit logs

2. **API Routes** (`routes/chat_moderation.rs`)
   - RESTful endpoints for moderation operations
   - Request/response serialization
   - Error handling and validation

3. **Database Schema** (`migrations/025_chat_moderation.sql`)
   - Persistent storage for moderation state
   - Audit trail of moderation actions
   - Helper functions for common queries

### Database Tables

- **chat_banned_users**: Persistent ban records
- **chat_muted_users**: Persistent mute records
- **chat_word_filters**: Word filter patterns
- **chat_slow_mode**: Slow mode configuration per pool
- **chat_moderation_logs**: Audit trail of moderation actions
- **chat_moderated_messages**: Log of moderated messages

### Moderation Actions

Supported actions in audit logs:
- `Mute`: User muted
- `Unmute`: User unmuted
- `Ban`: User banned
- `Unban`: User unbanned
- `WordFilterAdded`: New word filter created
- `WordFilterRemoved`: Word filter deleted
- `SlowModeEnabled`: Slow mode activated
- `SlowModeDisabled`: Slow mode deactivated
- `MessageModerated`: Message was filtered

## Usage Examples

### Example: Set Up a Pool's Moderation

```bash
# Enable slow mode
curl -X POST http://localhost:8000/api/v1/pools/1/moderation/slow-mode \
  -H "Content-Type: application/json" \
  -d '{
    "enabled": true,
    "seconds_between_messages": 3
  }'

# Add word filter
curl -X POST http://localhost:8000/api/v1/pools/1/moderation/word-filters \
  -H "Content-Type: application/json" \
  -d '{
    "pattern": "spam",
    "replacement": "****",
    "case_sensitive": false
  }'

# Ban a problematic user
curl -X POST http://localhost:8000/api/v1/pools/1/moderation/ban \
  -H "Content-Type: application/json" \
  -d '{
    "user_address": "0x123...",
    "reason": "Repeated spam violations",
    "duration_minutes": null
  }'
```

### Example: Moderate an Incoming Message

```bash
curl -X POST http://localhost:8000/api/v1/pools/1/moderation/moderate-message \
  -H "Content-Type: application/json" \
  -d '{
    "user_address": "0x456...",
    "message": "Check out this spam link!"
  }'
```

**Response** (message would be allowed with filtering):
```json
{
  "success": true,
  "data": {
    "allowed": true,
    "moderated_text": "Check out this **** link!",
    "filtered_words": ["spam"],
    "reason": null
  }
}
```

## Security Considerations

1. **Authentication**: Moderation endpoints should require organizer/admin authentication
2. **Authorization**: Only pool organizers can moderate their pool's chat
3. **Audit Trail**: All moderation actions are logged for compliance
4. **Rate Limiting**: Consider rate-limiting moderation API calls
5. **Input Validation**: Word filters are validated to prevent regex injection
6. **Data Privacy**: User addresses in logs should be treated as sensitive

## Performance

- **In-Memory Cache**: Active moderation rules cached in memory for fast lookups
- **Database Persistence**: Changes persisted to PostgreSQL for durability
- **Batch Operations**: Support for filtering multiple messages efficiently
- **Indexing**: Database indexes on pool_id, user_address, and timestamp

## Future Enhancements

1. **Automated Moderation**: ML-based content classification
2. **User Appeals**: Allow banned/muted users to appeal moderation decisions
3. **Moderation Queues**: Review queue for borderline messages
4. **Custom Rules**: Regex and boolean logic for complex rules
5. **Statistics**: Moderation analytics and reporting
6. **Integration**: WebSocket events for real-time moderation updates
7. **Templates**: Pre-configured moderation rule templates
8. **Delegation**: Allow multiple moderators per pool
9. **Warnings**: Progressive discipline system before bans
10. **Automatic Expiry**: Automatic unmuting/unbanning after duration

## Testing

Run tests with:
```bash
cd backend
cargo test chat_moderation
```

Tests cover:
- User banning and unbanning
- User muting and unmuting
- Slow mode configuration
- Word filter creation and removal
- Message moderation with filters
- Banned user message blocking
- Moderation log tracking
