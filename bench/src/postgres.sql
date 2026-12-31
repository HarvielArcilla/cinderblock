-- The algorithm of Cinderblock, one step away from what changed at a time.
DROP TABLE IF EXISTS items, bases, inputs;
DROP SEQUENCE IF EXISTS clock, basis;
CREATE SEQUENCE clock;
CREATE SEQUENCE basis;
CREATE TABLE items (id int, valid bool NOT NULL DEFAULT false, place bigint NOT NULL DEFAULT 0,
  early int NOT NULL DEFAULT 0, source bool NOT NULL DEFAULT false,
  removed bool NOT NULL DEFAULT false) WITH (fillfactor = 70);
CREATE TABLE bases (id int, item int NOT NULL, missing int NOT NULL, early bool NOT NULL)
  WITH (fillfactor = 70);
CREATE TABLE inputs (basis int NOT NULL, item int NOT NULL);

-- The latest place among the inputs of a basis.
CREATE OR REPLACE FUNCTION last_place(b int) RETURNS bigint LANGUAGE sql STABLE AS $$
  SELECT max(p.place) FROM inputs n JOIN items p ON p.id = n.item WHERE n.basis = b
$$;

CREATE OR REPLACE FUNCTION rise(f int[]) RETURNS int[] LANGUAGE plpgsql AS $$
DECLARE up int[] := '{}'; c bigint; filled int[];
BEGIN
  LOOP
    c := nextval('clock');
    WITH v AS (UPDATE items i SET valid = true, place = CASE WHEN place > 0 AND (source OR
          EXISTS (SELECT FROM bases b WHERE b.item = i.id AND b.missing = 0
            AND last_place(b.id) < i.place)) THEN place ELSE c END
        WHERE id = ANY (f) AND NOT valid AND NOT removed AND (source OR
          EXISTS (SELECT FROM bases b WHERE b.item = i.id AND b.missing = 0))
        RETURNING id)
      SELECT array_agg(id) INTO f FROM v;
    IF f IS NULL THEN RETURN up; END IF;
    up := up || f;
    UPDATE bases b SET early = true FROM items i
      WHERE i.id = b.item AND i.id = ANY (f) AND b.missing = 0 AND last_place(b.id) < i.place;
    UPDATE items i SET early = source::int +
        (SELECT count(*) FROM bases b WHERE b.item = i.id AND b.early) WHERE id = ANY (f);
    WITH hit AS (SELECT basis, count(*) AS n FROM inputs WHERE item = ANY (f) GROUP BY basis),
      m AS (UPDATE bases b SET missing = missing - n FROM hit WHERE b.id = hit.basis
        RETURNING b.id, b.missing)
      SELECT array_agg(id) INTO filled FROM m WHERE missing = 0;
    IF filled IS NULL THEN RETURN up; END IF;
    WITH e AS (UPDATE bases b SET early = true FROM items i
        WHERE b.id = ANY (filled) AND NOT b.early AND i.id = b.item AND i.valid
          AND last_place(b.id) < i.place RETURNING b.item),
      n AS (SELECT item, count(*) AS n FROM e GROUP BY item)
      UPDATE items i SET early = early + n.n FROM n WHERE i.id = n.item;
    SELECT array_agg(DISTINCT item) INTO f FROM bases WHERE id = ANY (filled);
  END LOOP;
END $$;

CREATE OR REPLACE FUNCTION remove(xs int[]) RETURNS int[] LANGUAGE plpgsql AS $$
DECLARE down int[] := '{}'; f int[]; up int[];
BEGIN
  PERFORM pg_advisory_xact_lock(1); -- One change at a time, as they touch each other.
  WITH r AS (UPDATE items SET removed = true WHERE id = ANY (xs) RETURNING id, valid)
    SELECT array_agg(id) INTO f FROM r WHERE valid;
  WHILE f IS NOT NULL LOOP
    UPDATE items SET valid = false WHERE id = ANY (f);
    down := down || f;
    WITH hit AS (SELECT basis, count(*) AS n FROM inputs WHERE item = ANY (f) GROUP BY basis),
      was AS (SELECT b.id, b.early, n FROM bases b JOIN hit ON b.id = hit.basis),
      b AS (UPDATE bases b SET missing = missing + n, early = false FROM was WHERE b.id = was.id
        RETURNING b.item, was.early),
      n AS (SELECT item, count(*) AS n FROM b WHERE early GROUP BY item),
      i AS (UPDATE items i SET early = early - n.n FROM n WHERE i.id = n.item
        RETURNING i.id, i.valid, i.early)
      SELECT array_agg(id) INTO f FROM i WHERE valid AND early = 0;
  END LOOP;
  up := rise(down);
  IF up <> '{}' THEN
    SELECT array_agg(x) INTO down FROM unnest(down) x WHERE x NOT IN (SELECT unnest(up));
  END IF;
  RETURN down;
END $$;

CREATE OR REPLACE FUNCTION restore(xs int[]) RETURNS int[] LANGUAGE plpgsql AS $$
BEGIN
  PERFORM pg_advisory_xact_lock(1); -- One change at a time, as they touch each other.
  UPDATE items SET removed = false WHERE id = ANY (xs);
  RETURN rise(xs);
END $$;

CREATE OR REPLACE FUNCTION add_basis(x int, l int[]) RETURNS int[] LANGUAGE plpgsql AS $$
DECLARE b int; m int; e bool;
BEGIN
  PERFORM pg_advisory_xact_lock(1); -- One change at a time, as they touch each other.
  INSERT INTO items (id) VALUES (x) ON CONFLICT DO NOTHING;
  IF l = '{}' THEN
    UPDATE items SET source = true, early = early + 1 WHERE id = x AND NOT source;
  ELSE
    b := nextval('basis');
    INSERT INTO inputs SELECT b, unnest(l);
    SELECT count(*) INTO m FROM items WHERE id = ANY (l) AND NOT valid;
    SELECT valid AND m = 0 AND last_place(b) < place INTO e FROM items WHERE id = x;
    INSERT INTO bases VALUES (b, x, m, e);
    IF e THEN UPDATE items SET early = early + 1 WHERE id = x; END IF;
  END IF;
  RETURN rise(ARRAY[x]);
END $$;
