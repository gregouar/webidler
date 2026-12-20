CREATE TABLE user_uniques_collection (
    user_id UUID NOT NULL REFERENCES users (user_id) ON DELETE CASCADE,
    realm_id TEXT NOT NULL,
    item_id TEXT NOT NULL,
    data_version TEXT NOT NULL,
    unlocked_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, realm_id, item_id)
);

CREATE TABLE realm_uniques_collection (
    realm_id TEXT NOT NULL,
    item_id TEXT NOT NULL,
    character_id UUID NOT NULL REFERENCES characters (character_id) ON DELETE CASCADE,
    data_version TEXT NOT NULL,
    unlocked_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (realm_id, item_id)
);
