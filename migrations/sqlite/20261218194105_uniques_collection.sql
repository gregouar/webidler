CREATE TABLE user_uniques_collection (
    user_id TEXT NOT NULL,
    realm_id TEXT NOT NULL,
    item_id TEXT NOT NULL,
    data_version TEXT NOT NULL,
    unlocked_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, realm_id, item_id),
    FOREIGN KEY (user_id) REFERENCES users (user_id) ON DELETE CASCADE
);

CREATE TABLE realm_uniques_collection (
    realm_id TEXT NOT NULL,
    item_id TEXT NOT NULL,
    character_id TEXT NOT NULL,
    data_version TEXT NOT NULL,
    unlocked_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (realm_id, item_id),
    FOREIGN KEY (character_id) REFERENCES characters (character_id) ON DELETE CASCADE
);
