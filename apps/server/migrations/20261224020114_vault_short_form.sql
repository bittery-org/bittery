-- Everybody in a Vault sees its short form and its colour, and whoever renames it may change them.
CREATE TYPE vault_color AS ENUM ('teal', 'blue', 'green', 'ochre', 'orange', 'red', 'pink', 'gray');
ALTER TABLE vault
    ADD COLUMN short_form text CHECK (char_length(short_form) BETWEEN 2 AND 5),
    ADD COLUMN color vault_color;
