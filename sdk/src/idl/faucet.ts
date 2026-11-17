/**
 * Program IDL in camelCase format in order to be used in JS/TS.
 *
 * Note that this is only a type helper and is not the actual IDL. The original
 * IDL can be found at `target/idl/faucet.json`.
 */
export type Faucet = {
  "address": "BX1EA7asuKwxMVHCjuMN67Hc6q52dSD5yQpzioh7jMEF",
  "metadata": {
    "name": "faucet",
    "version": "1.0.0",
    "spec": "0.1.0",
    "description": "Test-token faucet: an open, capped mint for the SOL and USDC stand-ins on localnet and devnet"
  },
  "instructions": [
    {
      "name": "initFaucet",
      "docs": [
        "Registers a mint whose authority is already this faucet's PDA."
      ],
      "discriminator": [
        122,
        64,
        137,
        151,
        7,
        139,
        100,
        57
      ],
      "accounts": [
        {
          "name": "faucet",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  102,
                  97,
                  117,
                  99,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "mint"
              }
            ]
          }
        },
        {
          "name": "mint"
        },
        {
          "name": "owner",
          "writable": true,
          "signer": true
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": [
        {
          "name": "symbol",
          "type": "string"
        },
        {
          "name": "maxMintPerCall",
          "type": "u64"
        }
      ]
    },
    {
      "name": "mint",
      "docs": [
        "Open: mints `amount` raw units to `to`."
      ],
      "discriminator": [
        51,
        57,
        225,
        47,
        182,
        146,
        137,
        166
      ],
      "accounts": [
        {
          "name": "faucet",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  102,
                  97,
                  117,
                  99,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "mint"
              }
            ]
          }
        },
        {
          "name": "mint",
          "writable": true,
          "relations": [
            "faucet"
          ]
        },
        {
          "name": "to",
          "writable": true
        },
        {
          "name": "tokenProgram",
          "address": "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
        }
      ],
      "args": [
        {
          "name": "amount",
          "type": "u64"
        }
      ]
    },
    {
      "name": "setMaxMintPerCall",
      "discriminator": [
        193,
        152,
        26,
        235,
        16,
        195,
        197,
        69
      ],
      "accounts": [
        {
          "name": "faucet",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  102,
                  97,
                  117,
                  99,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "faucet.mint",
                "account": "faucet"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "faucet"
          ]
        }
      ],
      "args": [
        {
          "name": "maxMintPerCall",
          "type": "u64"
        }
      ]
    }
  ],
  "accounts": [
    {
      "name": "faucet",
      "discriminator": [
        146,
        11,
        249,
        142,
        199,
        197,
        61,
        0
      ]
    }
  ],
  "errors": [
    {
      "code": 6000,
      "name": "zeroAmount",
      "msg": "amount must be positive"
    },
    {
      "code": 6001,
      "name": "aboveCap",
      "msg": "amount is above the per-call cap"
    },
    {
      "code": 6002,
      "name": "zeroCap",
      "msg": "max_mint_per_call must be positive"
    },
    {
      "code": 6003,
      "name": "wrongAuthority",
      "msg": "the mint's authority must be the faucet PDA"
    },
    {
      "code": 6004,
      "name": "symbolTooLong",
      "msg": "symbol is at most 10 bytes"
    }
  ],
  "types": [
    {
      "name": "faucet",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "mint",
            "type": "pubkey"
          },
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "maxMintPerCall",
            "type": "u64"
          },
          {
            "name": "symbol",
            "type": "string"
          },
          {
            "name": "bump",
            "type": "u8"
          }
        ]
      }
    }
  ]
};
