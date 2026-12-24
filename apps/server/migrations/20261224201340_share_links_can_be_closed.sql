-- What the administrators decide for the whole Server. One row, or none as long as nobody changed it.
CREATE TABLE "server_setting" (
	"only_row" boolean PRIMARY KEY DEFAULT true CHECK ("only_row"),
	"share_links_open" boolean NOT NULL
);
