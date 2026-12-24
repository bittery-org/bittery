-- Which Items a User starred. Only this User sees it, and it does not change the Item.
CREATE TABLE item_favorite (
    user_id text NOT NULL REFERENCES "user"(id) ON DELETE CASCADE,
    item_id text NOT NULL REFERENCES item(id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, item_id)
);
CREATE INDEX item_favorite_item_id_idx ON item_favorite (item_id);
ALTER TABLE item DROP COLUMN favorite;

-- Goes to the devices of this User only.
ALTER TYPE public.sync_event_type ADD VALUE 'item_favorite_updated';
