//! REST API request and response bodies (`/v1`, architecture.md §9).
//!
//! Every route below is relative to the server's base URL. Requests and
//! responses are JSON with the crate's wire conventions; errors are
//! [`ApiError`](crate::ApiError) bodies. Authenticated routes take
//! `Authorization: Bearer <token>` with the token from [`AuthResponse`], or
//! `Authorization: Bot <token>` with a bot's token from [`BotToken`]. Bots
//! cannot log in, create or join guilds, manage bots, or use DMs and
//! friends.
//!
//! | Route | Body → Response |
//! |---|---|
//! | `GET /v1/health` | → [`Health`] |
//! | `POST /v1/auth/register` | [`RegisterRequest`] → `201` [`EmailVerification`] (no session until the e-mail is verified) |
//! | `POST /v1/auth/verify-email` | [`VerifyEmailRequest`] → [`AuthResponse`] |
//! | `POST /v1/auth/verify-email/resend` | [`ResendVerificationRequest`] → [`EmailVerification`] |
//! | `POST /v1/auth/login` | [`LoginRequest`] → [`AuthResponse`] (`403` [`ApiError::EmailNotVerified`](crate::ApiError::EmailNotVerified) while the e-mail is not verified, `403` [`ApiError::AccountPendingDeletion`](crate::ApiError::AccountPendingDeletion) while the account waits for its deletion) |
//! | `POST /v1/auth/restore` | [`LoginRequest`] → [`AuthResponse`]: cancels a pending account deletion (else exactly a login) |
//! | `POST /v1/auth/logout` | → 204 |
//! | `POST /v1/auth/logout-others` | people only: ends every other session → [`SessionsRevoked`] |
//! | `POST /v1/auth/password` | people only, [`ChangePasswordRequest`] → [`SessionsRevoked`] (every other session ends) |
//! | `POST /v1/auth/password-reset` | [`PasswordResetRequest`] → [`PasswordReset`] (the same answer whether the account exists or not) |
//! | `POST /v1/auth/password-reset/confirm` | [`ConfirmPasswordResetRequest`] → [`AuthResponse`] (every session ends; `403` [`ApiError::AccountPendingDeletion`](crate::ApiError::AccountPendingDeletion) like login) |
//! | `GET /v1/auth/availability?username=&email=` | → [`Availability`] |
//! | `GET /v1/admin/overview` | operators only → [`AdminOverview`] |
//! | `GET /v1/admin/users` | operators only → `[AdminUser]` |
//! | `GET /v1/admin/guilds` | operators only, [`AdminGuildsQuery`] → `[AdminGuild]` |
//! | `PATCH /v1/admin/guilds/{guild}` | operators only, [`SetGuildPlanRequest`] → [`AdminGuild`] |
//! | `GET /v1/users/@me` | → [`User`](crate::User) |
//! | `PATCH /v1/users/@me` | [`UpdateMeRequest`] → [`User`](crate::User) |
//! | `POST /v1/users/@me/username` | [`ChangeUsernameRequest`] (people only) → [`User`](crate::User) (at most [`USERNAME_CHANGES_PER_WINDOW`] per [`USERNAME_CHANGE_WINDOW_DAYS`] days, kept in the account's history) |
//! | `POST /v1/users/@me/delete` | [`DeleteAccountRequest`] (people only) → 204: closed now, purged after [`ACCOUNT_DELETION_DAYS`] (`409` [`ApiError::OwnsGuilds`](crate::ApiError::OwnsGuilds) while owning guilds) |
//! | `PUT /v1/users/@me/avatar` | raw image body (`Content-Type`, `Content-Length`; see [`media`]) → [`User`](crate::User) |
//! | `DELETE /v1/users/@me/avatar` | → [`User`](crate::User) |
//! | `PUT /v1/users/@me/banner` | raw image body → [`User`](crate::User) |
//! | `DELETE /v1/users/@me/banner` | → [`User`](crate::User) |
//! | `GET /v1/users/@me/entitlements` | → [`MyEntitlements`] (our plan, its expiry, our effective limits, every plan's, and the standard community's limits; ADR-142, ADR-146) |
//! | `GET /v1/users/@me/guilds` | → `[Guild]` |
//! | `DELETE /v1/users/@me/guilds/{guild}` | leave → 204 |
//! | `GET /v1/users/@me/dms` | → `[DmChannel]` (newest activity first) |
//! | `POST /v1/users/@me/dms` | [`CreateDmRequest`] → [`DmChannel`](crate::DmChannel) (`201` new, `200` an existing 1:1 DM) |
//! | `DELETE /v1/users/@me/dms/{channel}` | leave a group DM → 204 (`400` for a 1:1 DM) |
//! | `GET /v1/users/@me/relationships` | → `[Relationship]` (friends, pending requests and the users we blocked) |
//! | `POST /v1/users/@me/relationships` | [`FriendRequest`] → [`Relationship`](crate::Relationship) (`404` unknown user, or one who blocked us) |
//! | `PUT /v1/users/@me/relationships/{user}` | send a request to, or accept one from, `user` → [`Relationship`](crate::Relationship) (`404` as above; `400` if we blocked them) |
//! | `DELETE /v1/users/@me/relationships/{user}` | unfriend, cancel or decline → 204 (never unblocks) |
//! | `PUT /v1/users/@me/blocks/{user}` | block `user`: ends a friendship or pending request → [`Relationship`](crate::Relationship) (kind `blocked`) |
//! | `DELETE /v1/users/@me/blocks/{user}` | unblock → 204 (`404` if not blocked) |
//! | `POST /v1/guilds` | [`CreateGuildRequest`] → [`GuildSnapshot`] |
//! | `GET /v1/guilds/{guild}` | → [`GuildSnapshot`] |
//! | `PATCH /v1/guilds/{guild}` | [`UpdateGuildRequest`] → [`Guild`](crate::Guild) (`access` and the Keşfet fields need `MANAGE_GUILD` like the rest) |
//! | `GET /v1/discovery/guilds` | query [`DiscoveryQuery`] → [`DiscoveryPage`] (listed guilds that do not ban the caller; [`DISCOVERY_PER_MINUTE`]) |
//! | `GET /v1/guilds/{guild}/preview` | → [`DiscoveryGuild`] (`public` and `request` guilds, any guild of the caller; `404` otherwise) |
//! | `POST /v1/guilds/{guild}/join` | → [`GuildSnapshot`] (`public`; `409` [`ApiError::JoinRequestRequired`](crate::ApiError::JoinRequestRequired) for `request`, `403` [`ApiError::GuildClosed`](crate::ApiError::GuildClosed) for `closed`, `403` otherwise) |
//! | `POST /v1/guilds/{guild}/join-requests` | [`CreateJoinRequest`] (people only, `request` guilds) → [`JoinRequest`] |
//! | `DELETE /v1/guilds/{guild}/join-requests/@me` | withdraw the pending request → 204 |
//! | `GET /v1/guilds/{guild}/join-requests` | query [`JoinRequestsQuery`] (`KICK_MEMBERS`) → `[GuildJoinRequest]` (pending, oldest first) |
//! | `POST /v1/guilds/{guild}/join-requests/{user}/approve` | (`KICK_MEMBERS`) → 204; the user joins |
//! | `POST /v1/guilds/{guild}/join-requests/{user}/reject` | optional [`RejectJoinRequest`] (`KICK_MEMBERS`) → 204; [`JOIN_REQUEST_COOLDOWN_HOURS`] before they may ask again |
//! | `POST /v1/guilds/{guild}/transfer` | [`TransferGuildRequest`] (the owner) → 204 |
//! | `PUT /v1/guilds/{guild}/tag` | [`GuildTag`](crate::GuildTag) (`MANAGE_GUILD`) → [`Guild`](crate::Guild): `400` on `text` or `style.*`, `403` `TagStyleNotAllowed` (`40309`) beyond the basic look when the guild's limits lack `tag_styling` (ADR-143, ADR-146); `guildUpdate`, and `guildTagUpdate` to the wearers' peers |
//! | `DELETE /v1/guilds/{guild}/tag` | (`MANAGE_GUILD`) → [`Guild`](crate::Guild); takes it off every wearer (`guildTagUpdate` with no tag) |
//! | `POST /v1/guilds/{guild}/delete` | [`DeleteGuildRequest`] (the owner) → 204; members get `guildDelete` |
//! | `GET /v1/guilds/{guild}/reports` | query [`GuildReportsQuery`] (`MANAGE_MESSAGES`) → `[GuildReport]` (newest first, the channels where the caller has it) |
//! | `PATCH /v1/guilds/{guild}/reports/{report}` | [`UpdateReportRequest`] (`MANAGE_MESSAGES` in the report's channel) → 204 |
//! | `POST /v1/reports` | [`CreateReportRequest`] (people only) → [`ReportCreated`] |
//! | `PUT /v1/guilds/{guild}/icon` | raw image body (`MANAGE_GUILD`) → [`Guild`](crate::Guild) |
//! | `DELETE /v1/guilds/{guild}/icon` | (`MANAGE_GUILD`) → [`Guild`](crate::Guild) |
//! | `PUT /v1/guilds/{guild}/banner` | raw image body (`MANAGE_GUILD`) → [`Guild`](crate::Guild) |
//! | `DELETE /v1/guilds/{guild}/banner` | (`MANAGE_GUILD`) → [`Guild`](crate::Guild) |
//! | `GET /v1/guilds/{guild}/emojis` | → `[CustomEmoji]` (ADR-148; members, oldest first) |
//! | `POST /v1/guilds/{guild}/emojis` | query [`CreateEmojiQuery`], raw image body (`MANAGE_EXPRESSIONS`; the guild's `custom_emoji_slots`; re-encoded by the server) → `201` [`CustomEmoji`](crate::CustomEmoji) |
//! | `PATCH /v1/guilds/{guild}/emojis/{emoji}` | [`UpdateEmojiRequest`] (`MANAGE_EXPRESSIONS`) → [`CustomEmoji`](crate::CustomEmoji) |
//! | `DELETE /v1/guilds/{guild}/emojis/{emoji}` | (`MANAGE_EXPRESSIONS`) → 204 |
//! | `GET /v1/emojis/{emoji}` | the emoji's image ([`emoji_path`](crate::model::emoji::emoji_path); no auth) |
//! | `GET /v1/guilds/{guild}/channels` | → `[Channel]` (visible ones) |
//! | `POST /v1/guilds/{guild}/channels` | [`CreateChannelRequest`] → [`Channel`](crate::Channel) |
//! | `PATCH /v1/guilds/{guild}/channels` | a list of [`ChannelPositionUpdate`] (reorder, move between categories, `lockPermissions` syncs a moved channel with its new category; one transaction) → 204 |
//! | `GET /v1/guilds/{guild}/roles` | → `[Role]` |
//! | `POST /v1/guilds/{guild}/roles` | [`CreateRoleRequest`] → [`Role`](crate::Role) |
//! | `PATCH /v1/guilds/{guild}/roles` | a list of [`RolePositionUpdate`] (reorder by dragging; one transaction) → 204 |
//! | `PATCH /v1/guilds/{guild}/roles/{role}` | [`UpdateRoleRequest`] → [`Role`](crate::Role) |
//! | `DELETE /v1/guilds/{guild}/roles/{role}` | → 204 |
//! | `GET /v1/guilds/{guild}/members` | → `[GuildMember]` |
//! | `DELETE /v1/guilds/{guild}/members/{user}` | kick → 204 (`400` for a bot: delete it instead) |
//! | `PATCH /v1/guilds/{guild}/members/@me` | [`UpdateMemberRequest`] (the per-server nickname, ADR-131) → [`Member`](crate::Member) |
//! | `PUT /v1/guilds/{guild}/members/@me/avatar` | raw image body (the per-server avatar; limits and `profile` rate limit of the account's) → [`Member`](crate::Member) |
//! | `DELETE /v1/guilds/{guild}/members/@me/avatar` | → [`Member`](crate::Member) |
//! | `PUT /v1/guilds/{guild}/members/@me/banner` | raw image body → [`Member`](crate::Member) |
//! | `DELETE /v1/guilds/{guild}/members/@me/banner` | → [`Member`](crate::Member) |
//! | `PUT /v1/guilds/{guild}/members/@me/tag` | [`GuildTag`](crate::GuildTag) (one's own tag there, ADR-147: people only, `CHANGE_TAG`, the guild's `memberTags` on, the person's `member_tag` key, the guild's `tag_styling` for more than the basic look; the guild tag's text rules) → [`Member`](crate::Member) |
//! | `DELETE /v1/guilds/{guild}/members/@me/tag` | → [`Member`](crate::Member) |
//! | `DELETE /v1/guilds/{guild}/members/{user}/nick` | (`MANAGE_NICKNAMES`, higher rank; audited) → [`Member`](crate::Member) |
//! | `DELETE /v1/guilds/{guild}/members/{user}/avatar` | (`MANAGE_NICKNAMES`, higher rank; audited) → [`Member`](crate::Member) |
//! | `DELETE /v1/guilds/{guild}/members/{user}/banner` | (`MANAGE_NICKNAMES`, higher rank; audited) → [`Member`](crate::Member) |
//! | `DELETE /v1/guilds/{guild}/members/{user}/tag` | their own tag (ADR-147; `MANAGE_NICKNAMES`, higher rank; audited) → [`Member`](crate::Member) |
//! | `DELETE /v1/guilds/{guild}/members/{user}/profile` | the nickname, avatar, banner and own tag at once (`MANAGE_NICKNAMES`, higher rank; audited) → [`Member`](crate::Member) |
//! | `POST /v1/guilds/{guild}/members/{user}/nudge` | guild owner only: wake a member up (`nudge` event to their sessions) → 204 |
//! | `GET /v1/guilds/{guild}/bans` | (`BAN_MEMBERS`) → `[GuildBan]` (newest first) |
//! | `PUT /v1/guilds/{guild}/bans/{user}` | optional [`CreateBanRequest`] (`BAN_MEMBERS`, higher rank) → 204; removes the member and keeps them out |
//! | `DELETE /v1/guilds/{guild}/bans/{user}` | (`BAN_MEMBERS`) unban → 204 (`404` if not banned) |
//! | `GET /v1/guilds/{guild}/linked-ids` | people only (`MANAGE_WEBHOOKS`) → [`LinkedIds`] (ADR-171; newest first) |
//! | `PUT /v1/guilds/{guild}/linked-ids/discord/{externalId}` | [`SetLinkedIdRequest`] (people only, `MANAGE_WEBHOOKS`; [`LINKED_ID_WRITES_PER_MINUTE`]) → [`LinkedId`]; replaces that ID's and that member's earlier link; `400` for an ID that is not 15 to 20 digits, a bot, or beyond [`MAX_LINKED_IDS_PER_GUILD`]; `404` when the user is no member |
//! | `DELETE /v1/guilds/{guild}/linked-ids/discord/{externalId}` | (people only, `MANAGE_WEBHOOKS`) → 204 (`404` when there is none) |
//! | `GET /v1/guilds/{guild}/linked-ids/@me` | people only → [`LinkedIds`] (the caller's own: none or one) |
//! | `DELETE /v1/guilds/{guild}/linked-ids/@me/discord` | people only → 204 (`404` when there is none) |
//! | `GET /v1/guilds/{guild}/audit-log` | query [`AuditLogQuery`] (people only, `VIEW_AUDIT_LOG`; [`AUDIT_LOG_READS_PER_MINUTE`]) → [`AuditLogPage`] (ADR-172; newest first, [`AUDIT_LOG_DAYS`] days) |
//! | `GET /v1/guilds/{guild}/bots` | (`MANAGE_GUILD`) → [`GuildBots`] |
//! | `POST /v1/guilds/{guild}/bots` | [`CreateBotRequest`] (`MANAGE_GUILD`, plan's `max_bots`) → `201` [`BotToken`] |
//! | `POST /v1/guilds/{guild}/bots/{bot}/token` | (`MANAGE_GUILD`) new token, the old one stops working → [`BotToken`] |
//! | `DELETE /v1/guilds/{guild}/bots/{bot}` | (`MANAGE_GUILD`) → 204 |
//! | `PUT /v1/guilds/{guild}/members/{user}/roles/{role}` | → [`Member`](crate::Member) |
//! | `DELETE /v1/guilds/{guild}/members/{user}/roles/{role}` | → [`Member`](crate::Member) |
//! | `GET /v1/guilds/{guild}/invites` | → `[Invite]` |
//! | `POST /v1/guilds/{guild}/invites` | [`CreateInviteRequest`] → [`Invite`](crate::Invite) |
//! | `GET /v1/guilds/{guild}/voice-states` | → `[VoiceState]` (visible channels) |
//! | `PATCH /v1/guilds/{guild}/voice-states/@me` | [`UpdateVoiceStateRequest`] → [`VoiceState`](crate::VoiceState) |
//! | `PATCH /v1/guilds/{guild}/voice-states/{user}` | [`ModerateVoiceStateRequest`] (server mute/deafen) → 204 |
//! | `DELETE /v1/guilds/{guild}/voice-states/{user}` | disconnect from voice (`MOVE_MEMBERS`) → 204 |
//! | `POST /v1/guilds/{guild}/voice-states/{user}/move` | [`MoveVoiceMemberRequest`] → 204 |
//! | `GET /v1/channels/{channel}` | → [`Channel`](crate::Channel) |
//! | `PATCH /v1/channels/{channel}` | [`UpdateChannelRequest`] → [`Channel`](crate::Channel) |
//! | `DELETE /v1/channels/{channel}` | → 204 |
//! | `GET /v1/channels/{channel}/messages` | query [`MessageQuery`] → `[Message]` |
//! | `POST /v1/channels/{channel}/messages` | [`CreateMessageRequest`] → [`Message`](crate::Message) |
//! | `PATCH /v1/channels/{channel}/messages/{message}` | [`UpdateMessageRequest`] → [`Message`](crate::Message) |
//! | `DELETE /v1/channels/{channel}/messages/{message}` | → 204 |
//! | `POST /v1/channels/{channel}/messages/{message}/ack` | mark read up to `message` (people only; never moves back) → [`ReadState`]; the user's other devices get `readStateUpdate` |
//! | `POST /v1/channels/{channel}/messages/{message}/interactions` | [`CreateInteractionRequest`] (people only: a button was clicked) → [`InteractionResponse`] once the message's bot answered |
//! | `PUT /v1/channels/{channel}/messages/{message}/reactions/{emoji}/@me` | react (`VIEW_CHANNEL` + `READ_MESSAGE_HISTORY`, plus `ADD_REACTIONS` for an emoji not yet under the message; at most [`MAX_REACTIONS_PER_MESSAGE`](limits::MAX_REACTIONS_PER_MESSAGE) different ones) → 204 |
//! | `DELETE /v1/channels/{channel}/messages/{message}/reactions/{emoji}/@me` | take one's reaction back → 204 |
//! | `DELETE /v1/channels/{channel}/messages/{message}/reactions/{emoji}/{user}` | remove someone's reaction (`MANAGE_MESSAGES`) → 204 |
//! | `GET /v1/channels/{channel}/messages/{message}/reactions/{emoji}` | query [`ReactionUsersQuery`] → `[User]` (in the order they reacted) |
//! | `DELETE /v1/channels/{channel}/messages/{message}/reactions/{emoji}` | remove every reaction of `emoji` (`MANAGE_MESSAGES`) → 204 |
//! | `DELETE /v1/channels/{channel}/messages/{message}/reactions` | remove every reaction (`MANAGE_MESSAGES`) → 204 |
//! | `PUT /v1/channels/{channel}/messages/{message}/poll/votes` | [`VotePollRequest`] (`VIEW_CHANNEL`; replaces the caller's vote set, `[]` withdraws; [`POLL_VOTES_PER_MINUTE`](limits::POLL_VOTES_PER_MINUTE)) → 204; viewers get `messagePollVote` |
//! | `POST /v1/channels/{channel}/messages/{message}/poll/end` | end the poll early (its author, or `MANAGE_MESSAGES`) → [`Message`](crate::Message); viewers get `messageUpdate` |
//! | `GET /v1/channels/{channel}/messages/{message}/poll/votes/{answer}` | query [`PollVotersQuery`] → `[User]` (in the order they voted) |
//! | `POST /v1/channels/{channel}/messages/{message}/translation` | [`TranslateRequest`] (people only; who can read the message; the guild's plan has `translation`, or in a DM the caller's operator switch; after the consent) → [`Translation`], cached per message and language ([`translation`]) |
//! | `POST /v1/channels/{channel}/messages/{message}/attachments/{attachment}/transcript` | a voice recording's transcript (ADR-136; who may read the channel; [`TRANSCRIPTS_PER_HOUR`](limits::TRANSCRIPTS_PER_HOUR) new ones) → [`Transcript`] (`200`, stored) or [`TranscriptPending`] (`202`; the caller's sessions get `attachmentTranscript`); `503` `TranscriptionUnavailable`, `429` `TranscriptionBusy`, `422` `TranscriptionFailed` |
//! | `POST /v1/interactions/{interaction}/callback` | [`InteractionCallback`] (the interaction's bot) → [`InteractionResponse`] |
//! | `POST /v1/interactions/{interaction}/followup` | [`InteractionFollowup`] (the interaction's bot, after its callback) → [`Message`](crate::Message) (ephemeral) |
//! | `POST /v1/channels/{channel}/typing` | → 204 |
//! | `GET /v1/channels/{channel}/webhooks` | (`MANAGE_WEBHOOKS`, the channel in view) → `[Webhook]` (oldest first) |
//! | `POST /v1/channels/{channel}/webhooks` | [`CreateWebhookRequest`] (`MANAGE_WEBHOOKS` + `SEND_MESSAGES` there; [`MAX_WEBHOOKS_PER_CHANNEL`](limits::MAX_WEBHOOKS_PER_CHANNEL)) → `201` [`WebhookToken`] |
//! | `GET /v1/webhooks/{webhook}` | (`MANAGE_WEBHOOKS`) → [`Webhook`] |
//! | `PATCH /v1/webhooks/{webhook}` | [`UpdateWebhookRequest`] (`MANAGE_WEBHOOKS`) → [`Webhook`] |
//! | `DELETE /v1/webhooks/{webhook}` | (`MANAGE_WEBHOOKS`) → 204; its URL stops working, its messages stay |
//! | `POST /v1/webhooks/{webhook}/token` | (`MANAGE_WEBHOOKS`) a new token, the old URL stops working → [`WebhookToken`] |
//! | `PUT /v1/webhooks/{webhook}/avatar` | raw image body (`MANAGE_WEBHOOKS`; the avatar limits) → [`Webhook`] |
//! | `DELETE /v1/webhooks/{webhook}/avatar` | (`MANAGE_WEBHOOKS`) → [`Webhook`] |
//! | `POST /v1/webhooks/{webhook}/messages` | [`ExecuteWebhookRequest`] (the app's embed builder: `MANAGE_WEBHOOKS` + `SEND_MESSAGES` in its channel, no token) → `201` [`Message`](crate::Message) |
//! | `PATCH /v1/webhooks/{webhook}/messages/{message}` | [`EditWebhookMessageRequest`] (as above, the webhook's own message) → [`Message`](crate::Message) |
//! | `DELETE /v1/webhooks/{webhook}/messages/{message}` | (as above) → 204 |
//! | `POST /v1/webhooks/{webhook}/{token}` | [`ExecuteWebhookRequest`], query [`ExecuteWebhookQuery`] (**no auth header**: the token is the credential; [`WEBHOOK_EXECUTES_PER_MINUTE`](limits::WEBHOOK_EXECUTES_PER_MINUTE)) → 204, or `200` [`Message`](crate::Message) with `wait=true` |
//! | `PATCH /v1/webhooks/{webhook}/{token}/messages/{message}` | [`EditWebhookMessageRequest`] (no auth header; its own message) → [`Message`](crate::Message) |
//! | `DELETE /v1/webhooks/{webhook}/{token}/messages/{message}` | (no auth header; its own message) → 204 |
//! | `POST /v1/channels/{channel}/attachments` | raw file body (`Content-Type`, `Content-Length`, `X-Filename` percent-encoded), optional query [`UploadQuery`] (a voice message, an image's placeholder, or an HD original with `hdOf`) → [`Attachment`](crate::Attachment) (pending until a message links it) |
//! | `GET /v1/attachments/{attachment}/{filename}` | query `exp`, `sig` (from `Attachment.url`; no auth header) → the file |
//! | `GET /v1/media/{kind}/{owner}/{hash}` | ([`media_path`]; no auth, cached forever) → the image |
//! | `GET /v1/media/{kind}/{guild}/{user}/{hash}` | a member's per-server image ([`member_media_path`]; no auth, cached forever) → the image |
//! | `POST /v1/channels/{channel}/voice/join` | [`VoiceJoinRequest`] → [`VoiceJoinResponse`] (`409`/`40921`: the account's other device class is in that room) |
//! | `POST /v1/channels/{channel}/voice/camera` | [`CameraJoinRequest`] (optional) → [`CameraJoinResponse`] (mobile sessions; `409`/`40922`, `40923`; with `screen`: the phone's screen as a server share, `403` `PlanLimitReached { server_stream }`, `409`/`40926`; ADR-150) |
//! | `PUT /v1/channels/{channel}/voice/p2p` | [`StartP2pStreamRequest`] → [`P2pStreamResponse`] (a direct share, ADR-150; `409`/`40926` `StreamInUse`, `409`/`40922` for a phone without its desktop there) |
//! | `DELETE /v1/channels/{channel}/voice/p2p` | → `204` (ends the caller's direct share there) |
//! | `POST /v1/channels/{channel}/voice/p2p/watch` | [`P2pWatchRequest`] → [`P2pWatchResponse`] (`409`/`40927` `P2pShareFull`, `409`/`40928` `NotSharingP2p`) |
//! | `POST /v1/voice/p2p/{session}` | [`P2pSignalRequest`] → `204` (relayed as `p2pSignal`; `404`/`40401` `P2pSessionGone`) |
//! | `GET /v1/invites/{code}` | → [`InvitePreview`] (no auth; `access` says whether a `closed` guild refuses it) |
//! | `POST /v1/invites/{code}` | join → [`GuildSnapshot`] (`403` [`ApiError::GuildClosed`](crate::ApiError::GuildClosed) for a `closed` guild) |
//! | `DELETE /v1/invites/{code}` | → 204 |
//! | `PUT /v1/users/@me/push` | [`RegisterPushRequest`] (people only) → [`PushRegistration`] (this login session's push token, §8.1) |
//! | `DELETE /v1/users/@me/push` | → 204 (also ends with sign-out) |
//! | `GET /v1/users/@me/notification-settings` | people only → [`NotificationSettings`] |
//! | `PATCH /v1/users/@me/notification-settings` | [`NotificationSettingsPatch`] (people only; merges, `null` deletes) → [`NotificationSettings`]; every session of the user gets `notificationSettingsUpdate` |
//! | `GET /v1/users/@me/preferences` | people only → [`Preferences`] (sounds and status colours, ADR-163..165; the defaults until changed) |
//! | `PATCH /v1/users/@me/preferences` | [`PreferencesPatch`] (people only; changes what it names) → [`Preferences`]; every session of the user gets `preferencesUpdate` |
//! | `GET /v1/users/@me/consents` | people only → [`Consents`] (the e-mail consent, ADR-104) |
//! | `PATCH /v1/users/@me/consents` | [`UpdateConsentsRequest`] (people only; absent fields stay) → [`Consents`]: gives or withdraws the e-mail consent |
//! | `GET /v1/users/@me/translation` | people only → [`TranslationSettings`] (ADR-140) |
//! | `PATCH /v1/users/@me/translation` | [`UpdateTranslationSettings`] (people only) → [`TranslationSettings`] |
//! | `PUT /v1/users/@me/translation-consent` | [`TranslationConsentRequest`] (people only) → [`TranslationSettings`]; `DELETE` withdraws → [`TranslationSettings`] |
//! | `GET /v1/updates/{channel}/{target}/{arch}/{version}` | query `installId` → [`UpdateInfo`] or 204 |
//! | `GET /v1/gateway?v=1` | WebSocket upgrade, see [`gateway`](crate::gateway) |
//!
//! The `/v1/channels/{channel}/messages` (and `/messages/{message}`,
//! `/messages/{message}/ack`), `/typing` and `/attachments` routes also take
//! a DM's ID: every
//! participant may read, send, type and upload; edits and deletes are the
//! author's only. For anyone else the DM does not exist (`404`). The other
//! `/v1/channels/{channel}` routes are for guild channels only.
//!
//! Server-internal routes (not for clients): `POST /v1/livekit/webhook`.

mod account;
mod admin;
mod audit_log;
mod auth;
mod bot;
mod channel;
mod discovery;
mod dm;
mod emoji;
pub mod gif;
mod guild;
mod interaction;
mod invite;
pub mod legal;
pub mod limits;
mod linked_id;
pub mod media;
mod message;
pub mod notifications;
pub mod preferences;
pub mod push;
mod read_state;
mod relationship;
mod report;
pub mod stats;
pub mod tier;
pub mod translation;
mod update;
mod user;
mod voice;
mod webhook;

pub use account::{
    ACCOUNT_DELETION_DAYS, ChangeUsernameRequest, DeleteAccountRequest, DeleteGuildRequest,
    TransferGuildRequest, USERNAME_CHANGE_WINDOW_DAYS, USERNAME_CHANGES_PER_WINDOW,
};
pub use admin::{
    AdminAction, AdminGuild, AdminGuildsQuery, AdminOverview, AdminSession, AdminUser,
    Availability, AvailabilityQuery, SetGuildPlanRequest,
};
pub use audit_log::{
    AUDIT_LOG_DAYS, AUDIT_LOG_MERGE_SECS, AUDIT_LOG_READS_PER_MINUTE, AuditChange, AuditGroup,
    AuditLogEntry, AuditLogPage, AuditLogQuery, AuditTarget, AuditTargetKind,
    DEFAULT_AUDIT_LOG_PAGE, MAX_AUDIT_LOG_PAGE,
};
pub use auth::{
    AuthResponse, ChangePasswordRequest, ConfirmPasswordResetRequest, EmailVerification,
    LoginRequest, Password, PasswordReset, PasswordResetRequest, RegisterRequest,
    ResendVerificationRequest, SessionsRevoked, VerifyEmailRequest,
};
pub use bot::{Bot, BotToken, CreateBotRequest, GuildBots};
pub use channel::{ChannelPositionUpdate, CreateChannelRequest, UpdateChannelRequest};
pub use discovery::{
    CreateJoinRequest, DISCOVERY_PER_MINUTE, DiscoveryGuild, DiscoveryPage, DiscoveryQuery,
    DiscoverySort, GuildJoinRequest, JOIN_REQUEST_COOLDOWN_HOURS, JOIN_REQUEST_RETENTION_DAYS,
    JOIN_REQUESTS_PER_HOUR, JoinRequest, JoinRequestStatus, JoinRequestsQuery, MAX_DISCOVERY_PAGE,
    MAX_GUILD_DESCRIPTION_LEN, MAX_JOIN_REQUEST_MESSAGE_LEN, MAX_JOIN_REQUEST_PAGE,
    RejectJoinRequest,
};
pub use dm::CreateDmRequest;
pub use emoji::{CreateEmojiQuery, UpdateEmojiRequest};
pub use gif::{
    DEFAULT_GIF_PAGE, GifCategory, GifPage, GifQuery, GifStatus, MAX_GIF_PAGE, MAX_GIF_QUERY_CHARS,
    MIN_GIF_PAGE, SendGif, is_gif_id,
};
pub use guild::{
    ChannelPermissions, CreateBanRequest, CreateGuildRequest, CreateRoleRequest, GuildBan,
    GuildMember, GuildProfilePart, GuildSnapshot, RolePositionUpdate, UpdateGuildRequest,
    UpdateMemberRequest, UpdateRoleRequest,
};
pub use interaction::{
    CreateInteractionRequest, InteractionCallback, InteractionFollowup, InteractionResponse,
    InteractionResponseKind,
};
pub use invite::{CreateInviteRequest, InvitePreview};
pub use linked_id::{
    LINKED_ID_DIGITS, LINKED_ID_WRITES_PER_MINUTE, LinkedId, LinkedIdProvider, LinkedIds,
    MAX_LINKED_IDS_PER_GUILD, SetLinkedIdRequest, linked_external_id_ok,
};
pub use media::{MediaKind, media_path, member_media_path};
pub use message::{
    CreateMessageRequest, MAX_MESSAGE_ATTACHMENTS, MessageQuery, PollVotersQuery,
    ReactionUsersQuery, Transcript, TranscriptPending, TranscriptState, UpdateMessageRequest,
    UploadQuery, VotePollRequest,
};
pub use notifications::{
    DmNotificationPatch, DmNotificationSettings, GlobalNotificationPatch,
    GlobalNotificationSettings, GuildNotificationPatch, GuildNotificationSettings, MutePreset,
    MuteUntil, NotificationKind, NotificationLevel, NotificationScope, NotificationSettings,
    NotificationSettingsPatch, NotificationSurface, NotificationTypes, NotificationTypesPatch,
    ReactionBursts, ReactionStep, ScopeNotificationPatch, ScopeNotificationSettings,
};
pub use preferences::{
    Preferences, PreferencesPatch, SoundEvent, SoundPreferences, SoundPreferencesPatch, SoundSet,
    StatusColors, parse_hex_color,
};
pub use push::{
    PushData, PushKind, PushProvider, PushRegistration, PushSettings, RegisterPushRequest,
    SOUND_FILES, sound_file,
};
pub use read_state::ReadState;
pub use relationship::FriendRequest;
pub use report::{
    CreateReportRequest, GuildReport, GuildReportsQuery, MAX_REPORT_DETAILS_LEN, MAX_REPORT_PAGE,
    REPORTS_PER_HOUR, ReportCreated, ReportReason, ReportSnapshot, ReportStatus, ReportTarget,
    ReportedAttachment, UpdateReportRequest,
};
pub use stats::{
    DEFAULT_STATS_PAGE, GuildActivityTotals, GuildStatsQuery, GuildStatsResponse, MAX_STATS_PAGE,
    MemberActivityEntry, StatsSort,
};
pub use tier::{MyEntitlements, TierLimits, guild_entitlements};
pub use translation::{
    MAX_TRANSLATION_INPUT_CHARS, MAX_TRANSLATION_LANGUAGES, TranslateRequest, Translation,
    TranslationConsentRequest, TranslationSettings, UpdateTranslationSettings,
};
pub use update::{Health, UpdateInfo};
pub use user::{Consents, UpdateConsentsRequest, UpdateMeRequest};
pub use voice::{
    CameraJoinRequest, CameraJoinResponse, DIRECT_CONNECT_TIMEOUT_SECS, DIRECT_PAIR_STALE_SECS,
    DIRECT_ROOM_CALLS_PER_MINUTE, DIRECT_SIGNALS_PER_MINUTE, DIRECT_VOICE_LEASE_SECS,
    DIRECT_VOICE_MAX_MEMBERS, DIRECT_VOICE_RENEW_SECS, DirectPair, DirectPairState,
    DirectSignalRequest, DirectVoiceJoin, DirectVoiceRoom, DisconnectVoiceMemberQuery, IceServer,
    LeaveDirectVoiceQuery, MemberVoiceStats, ModerateVoiceStateRequest, MoveVoiceMemberRequest,
    P2P_COMPANION_LEASE_SECS, P2P_MAX_CANDIDATE_BYTES, P2P_MAX_CANDIDATES, P2P_MAX_DIMENSION,
    P2P_MAX_SDP_BYTES, P2P_MAX_VIEWERS, P2P_SIGNALS_PER_MINUTE, P2P_STREAM_UPDATES_PER_MINUTE,
    P2P_WATCHES_PER_MINUTE, P2pSignalRequest, P2pStreamResponse, P2pWatchRequest, P2pWatchResponse,
    RenewDirectVoice, StartP2pStreamRequest, UpdateVoiceStateRequest, VOICE_STATS_LIVE_SECS,
    VOICE_STATS_MAX_MS, VOICE_STATS_READS_PER_MINUTE, VOICE_STATS_REPORT_SECS,
    VOICE_STATS_REPORTS_PER_MINUTE, VOICE_STATS_TTL_SECS, VoiceGrants, VoiceHealth,
    VoiceJoinRequest, VoiceJoinResponse, VoiceRoomStats, VoiceSource, VoiceStatsNumbers,
    VoiceStatsReport, VoiceStatsStatus,
};
pub use webhook::{
    CreateWebhookRequest, EditWebhookMessageRequest, ExecuteWebhookQuery, ExecuteWebhookRequest,
    UpdateWebhookRequest, WEBHOOK_TOKEN_PREFIX, Webhook, WebhookToken, webhook_execute_path,
};
