CREATE TABLE orders (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    attempt uuid UNIQUE NOT NULL,
    lines jsonb NOT NULL,
    total integer NOT NULL CHECK (total BETWEEN 1 AND 5000),
    currency text NOT NULL DEFAULT 'CLP' CHECK (currency = 'CLP'),
    mode text NOT NULL CHECK (mode IN ('mock', 'khipu')),
    status text NOT NULL CHECK (status IN ('pending', 'paid', 'canceled', 'unconfirmed')),
    payment_id text UNIQUE,
    payment_url text
);
