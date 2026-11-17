/**
 * Program IDL in camelCase format in order to be used in JS/TS.
 *
 * Note that this is only a type helper and is not the actual IDL. The original
 * IDL can be found at `target/idl/multiverse.json`.
 */
export type Multiverse = {
  "address": "CQuFBtK9oT3B5pRPzwCxfZtApmXrQmCbADKZ9CBgeFYQ",
  "metadata": {
    "name": "multiverse",
    "version": "2.0.0",
    "spec": "0.1.0",
    "description": "Origami Verse on Solana: conditional verse tokens, event oracle, pools, order book, money markets and the Root LP in one program"
  },
  "instructions": [
    {
      "name": "acceptOwner",
      "discriminator": [
        176,
        23,
        41,
        28,
        23,
        111,
        8,
        4
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "newOwner",
          "signer": true
        }
      ],
      "args": []
    },
    {
      "name": "accrue",
      "discriminator": [
        23,
        76,
        128,
        149,
        229,
        247,
        72,
        228
      ],
      "accounts": [
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        }
      ],
      "args": []
    },
    {
      "name": "addLiquidity",
      "discriminator": [
        181,
        157,
        89,
        67,
        143,
        182,
        52,
        72
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "pool",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  111,
                  111,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "pool.id",
                "account": "pool"
              }
            ]
          }
        },
        {
          "name": "position",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  111,
                  115,
                  105,
                  116,
                  105,
                  111,
                  110
                ]
              },
              {
                "kind": "account",
                "path": "pool.id",
                "account": "pool"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "optional": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "ledger.marketId",
                "account": "ledger"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "position",
            "ledger"
          ]
        }
      ],
      "args": [
        {
          "name": "amount0",
          "type": "u128"
        },
        {
          "name": "amount1",
          "type": "u128"
        },
        {
          "name": "minLiquidity",
          "type": "u128"
        }
      ]
    },
    {
      "name": "adminResolve",
      "discriminator": [
        90,
        215,
        29,
        95,
        17,
        61,
        118,
        229
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "event",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  101,
                  118,
                  101,
                  110,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "event.id",
                "account": "event"
              }
            ]
          }
        },
        {
          "name": "caller",
          "signer": true
        }
      ],
      "args": [
        {
          "name": "outcome",
          "type": "u8"
        }
      ]
    },
    {
      "name": "approveProposal",
      "discriminator": [
        136,
        108,
        102,
        85,
        98,
        114,
        7,
        147
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "proposer",
          "writable": true
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "terms",
          "type": {
            "option": {
              "defined": {
                "name": "openingTerms"
              }
            }
          }
        }
      ]
    },
    {
      "name": "borrow",
      "discriminator": [
        228,
        253,
        131,
        202,
        207,
        116,
        89,
        18
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "optional": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "loan",
          "writable": true
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger",
            "loan"
          ]
        }
      ],
      "args": [
        {
          "name": "amount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "cancelOrder",
      "discriminator": [
        95,
        129,
        237,
        240,
        8,
        49,
        223,
        132
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "book",
          "writable": true
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger"
          ]
        }
      ],
      "args": [
        {
          "name": "orderId",
          "type": "u64"
        }
      ]
    },
    {
      "name": "cancelProposal",
      "discriminator": [
        106,
        74,
        128,
        146,
        19,
        65,
        39,
        23
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "index",
          "writable": true
        },
        {
          "name": "proposerUser",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "proposal.proposer",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "proposer",
          "writable": true
        },
        {
          "name": "caller",
          "signer": true
        }
      ],
      "args": []
    },
    {
      "name": "claimUnused",
      "discriminator": [
        124,
        236,
        21,
        199,
        101,
        61,
        78,
        61
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "pledge",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  101,
                  100,
                  103,
                  101
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "writable": true,
          "signer": true,
          "relations": [
            "pledge"
          ]
        }
      ],
      "args": []
    },
    {
      "name": "closeAfterResolution",
      "discriminator": [
        60,
        151,
        76,
        33,
        204,
        94,
        216,
        216
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "loan",
          "writable": true,
          "optional": true
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger",
            "loan"
          ]
        }
      ],
      "args": [
        {
          "name": "budget",
          "type": {
            "option": "u128"
          }
        }
      ]
    },
    {
      "name": "closeLedger",
      "discriminator": [
        236,
        179,
        19,
        235,
        59,
        77,
        121,
        118
      ],
      "accounts": [
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "ledger.marketId",
                "account": "ledger"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "writable": true,
          "signer": true,
          "relations": [
            "ledger"
          ]
        }
      ],
      "args": []
    },
    {
      "name": "conditionalTrade",
      "discriminator": [
        44,
        27,
        51,
        121,
        184,
        31,
        203,
        63
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "loan",
          "writable": true,
          "optional": true
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger",
            "loan"
          ]
        }
      ],
      "args": [
        {
          "name": "buy",
          "type": "bool"
        },
        {
          "name": "amount",
          "type": "u128"
        },
        {
          "name": "mask",
          "type": "u8"
        },
        {
          "name": "plans",
          "type": {
            "vec": {
              "vec": {
                "defined": {
                  "name": "planFill"
                }
              }
            }
          }
        },
        {
          "name": "minOut",
          "type": {
            "vec": "u128"
          }
        },
        {
          "name": "toLending",
          "type": "bool"
        },
        {
          "name": "borrow",
          "type": "u128"
        }
      ]
    },
    {
      "name": "createEvent",
      "discriminator": [
        49,
        219,
        29,
        203,
        22,
        98,
        100,
        87
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "event",
          "writable": true
        },
        {
          "name": "owner",
          "writable": true,
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": [
        {
          "name": "question",
          "type": "string"
        },
        {
          "name": "outcomeNames",
          "type": {
            "vec": "string"
          }
        },
        {
          "name": "rule",
          "type": "string"
        },
        {
          "name": "deadlineSec",
          "type": "u64"
        },
        {
          "name": "source",
          "type": "string"
        },
        {
          "name": "category",
          "type": "u8"
        }
      ]
    },
    {
      "name": "createMarket",
      "discriminator": [
        103,
        226,
        97,
        235,
        200,
        188,
        251,
        254
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true
        },
        {
          "name": "owner",
          "writable": true,
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": []
    },
    {
      "name": "createPool",
      "discriminator": [
        233,
        146,
        209,
        142,
        207,
        104,
        64,
        188
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "docs": [
            "The market (verse pools); writable to register the pool."
          ],
          "writable": true,
          "optional": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "pool",
          "writable": true
        },
        {
          "name": "position",
          "writable": true
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "optional": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "ledger.marketId",
                "account": "ledger"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "writable": true,
          "signer": true,
          "relations": [
            "config",
            "ledger"
          ]
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": [
        {
          "name": "kind",
          "type": {
            "defined": {
              "name": "poolKind"
            }
          }
        },
        {
          "name": "amount0",
          "type": "u128"
        },
        {
          "name": "amount1",
          "type": "u128"
        }
      ]
    },
    {
      "name": "deposit",
      "discriminator": [
        242,
        35,
        198,
        137,
        82,
        225,
        242,
        182
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "from",
          "writable": true
        },
        {
          "name": "vault",
          "writable": true
        },
        {
          "name": "owner",
          "signer": true
        },
        {
          "name": "tokenProgram",
          "address": "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
        }
      ],
      "args": [
        {
          "name": "raw",
          "type": "u64"
        }
      ]
    },
    {
      "name": "depositCollateral",
      "discriminator": [
        156,
        131,
        142,
        116,
        146,
        247,
        162,
        120
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "optional": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "loan",
          "writable": true
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger",
            "loan"
          ]
        }
      ],
      "args": [
        {
          "name": "piece",
          "type": {
            "defined": {
              "name": "collateralKey"
            }
          }
        },
        {
          "name": "amount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "dispute",
      "discriminator": [
        216,
        92,
        128,
        146,
        202,
        85,
        135,
        73
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "event",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  101,
                  118,
                  101,
                  110,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "event.id",
                "account": "event"
              }
            ]
          }
        },
        {
          "name": "caller",
          "signer": true
        }
      ],
      "args": []
    },
    {
      "name": "fillOrder",
      "discriminator": [
        232,
        122,
        115,
        25,
        199,
        143,
        136,
        162
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "book",
          "writable": true
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger"
          ]
        }
      ],
      "args": [
        {
          "name": "orderId",
          "type": "u64"
        },
        {
          "name": "amount",
          "type": "u128"
        },
        {
          "name": "limitPrice",
          "type": "u128"
        }
      ]
    },
    {
      "name": "finalize",
      "discriminator": [
        171,
        61,
        218,
        56,
        127,
        115,
        12,
        217
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "event",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  101,
                  118,
                  101,
                  110,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "event.id",
                "account": "event"
              }
            ]
          }
        },
        {
          "name": "caller",
          "signer": true
        }
      ],
      "args": []
    },
    {
      "name": "fundInsurance",
      "discriminator": [
        58,
        216,
        37,
        162,
        201,
        50,
        20,
        66
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true
        }
      ],
      "args": [
        {
          "name": "tier",
          "type": "u8"
        },
        {
          "name": "amount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "initialize",
      "discriminator": [
        175,
        175,
        109,
        31,
        13,
        152,
        155,
        237
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "solMint"
        },
        {
          "name": "usdcMint"
        },
        {
          "name": "solVault",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "solMint"
              }
            ]
          }
        },
        {
          "name": "usdcVault",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "usdcMint"
              }
            ]
          }
        },
        {
          "name": "owner",
          "writable": true,
          "signer": true
        },
        {
          "name": "tokenProgram",
          "address": "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": [
        {
          "name": "disputeWindowSec",
          "type": "u64"
        }
      ]
    },
    {
      "name": "liquidate",
      "discriminator": [
        223,
        179,
        226,
        125,
        48,
        46,
        39,
        74
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "loan",
          "writable": true
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "liquidator"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "liquidator"
              }
            ]
          }
        },
        {
          "name": "liquidator",
          "signer": true
        }
      ],
      "args": [
        {
          "name": "repay",
          "type": {
            "option": "u128"
          }
        },
        {
          "name": "budget",
          "type": "u128"
        },
        {
          "name": "receive",
          "type": {
            "defined": {
              "name": "receive"
            }
          }
        },
        {
          "name": "minOut",
          "type": {
            "option": "u128"
          }
        }
      ]
    },
    {
      "name": "merge",
      "discriminator": [
        148,
        141,
        236,
        47,
        174,
        126,
        69,
        111
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger"
          ]
        }
      ],
      "args": [
        {
          "name": "asset",
          "type": {
            "defined": {
              "name": "asset"
            }
          }
        },
        {
          "name": "fromMasks",
          "type": "bytes"
        },
        {
          "name": "toMask",
          "type": "u8"
        },
        {
          "name": "amount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "openBook",
      "discriminator": [
        179,
        61,
        78,
        135,
        182,
        178,
        205,
        97
      ],
      "accounts": [
        {
          "name": "market",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "book",
          "writable": true
        },
        {
          "name": "payer",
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
          "name": "mask",
          "type": "u8"
        }
      ]
    },
    {
      "name": "openDeposit",
      "discriminator": [
        39,
        198,
        241,
        57,
        118,
        36,
        167,
        56
      ],
      "accounts": [
        {
          "name": "market",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "deposit",
          "writable": true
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
          "name": "tier",
          "type": "u8"
        }
      ]
    },
    {
      "name": "openEventProposal",
      "discriminator": [
        193,
        170,
        163,
        242,
        18,
        161,
        42,
        186
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "event",
          "writable": true
        },
        {
          "name": "market",
          "writable": true
        },
        {
          "name": "index",
          "writable": true
        },
        {
          "name": "payer",
          "writable": true,
          "signer": true
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": []
    },
    {
      "name": "openLedger",
      "discriminator": [
        54,
        103,
        189,
        232,
        236,
        251,
        119,
        42
      ],
      "accounts": [
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "arg",
                "path": "marketId"
              },
              {
                "kind": "arg",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "market",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "arg",
                "path": "marketId"
              }
            ]
          }
        },
        {
          "name": "payer",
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
          "name": "marketId",
          "type": "u64"
        },
        {
          "name": "owner",
          "type": "pubkey"
        }
      ]
    },
    {
      "name": "openLoan",
      "discriminator": [
        49,
        29,
        234,
        76,
        192,
        61,
        108,
        20
      ],
      "accounts": [
        {
          "name": "market",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "loan",
          "writable": true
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
          "name": "tier",
          "type": "u8"
        }
      ]
    },
    {
      "name": "openMarketProposal",
      "discriminator": [
        131,
        126,
        17,
        164,
        24,
        186,
        17,
        202
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true
        },
        {
          "name": "index",
          "writable": true
        },
        {
          "name": "payer",
          "writable": true,
          "signer": true
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": []
    },
    {
      "name": "openPools",
      "discriminator": [
        123,
        221,
        76,
        73,
        218,
        159,
        127,
        174
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "pool",
          "writable": true
        },
        {
          "name": "proposerUser",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "proposal.proposer",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "proposer",
          "writable": true
        },
        {
          "name": "payer",
          "writable": true,
          "signer": true
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": []
    },
    {
      "name": "openPosition",
      "discriminator": [
        135,
        128,
        47,
        77,
        15,
        152,
        240,
        49
      ],
      "accounts": [
        {
          "name": "pool",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  111,
                  111,
                  108
                ]
              },
              {
                "kind": "arg",
                "path": "poolId"
              }
            ]
          }
        },
        {
          "name": "position",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  111,
                  115,
                  105,
                  116,
                  105,
                  111,
                  110
                ]
              },
              {
                "kind": "arg",
                "path": "poolId"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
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
          "name": "poolId",
          "type": "u64"
        }
      ]
    },
    {
      "name": "openRootShare",
      "discriminator": [
        207,
        208,
        87,
        255,
        83,
        100,
        247,
        214
      ],
      "accounts": [
        {
          "name": "market",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "share",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  114,
                  111,
                  111,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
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
      "args": []
    },
    {
      "name": "openUser",
      "discriminator": [
        20,
        176,
        211,
        94,
        101,
        196,
        25,
        73
      ],
      "accounts": [
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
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
      "args": []
    },
    {
      "name": "pause",
      "discriminator": [
        211,
        22,
        221,
        251,
        74,
        121,
        193,
        47
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "caller",
          "signer": true
        }
      ],
      "args": [
        {
          "name": "flags",
          "type": "u32"
        },
        {
          "name": "reason",
          "type": "string"
        }
      ]
    },
    {
      "name": "pledge",
      "discriminator": [
        235,
        47,
        156,
        254,
        0,
        88,
        212,
        142
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "pledge",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  101,
                  100,
                  103,
                  101
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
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
          "name": "asset",
          "type": {
            "defined": {
              "name": "asset"
            }
          }
        },
        {
          "name": "amount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "postOrder",
      "discriminator": [
        241,
        172,
        254,
        140,
        77,
        72,
        246,
        132
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "book",
          "writable": true
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger"
          ]
        }
      ],
      "args": [
        {
          "name": "side",
          "type": {
            "defined": {
              "name": "side"
            }
          }
        },
        {
          "name": "price",
          "type": "u128"
        },
        {
          "name": "amount",
          "type": "u128"
        },
        {
          "name": "expirySec",
          "type": "u64"
        },
        {
          "name": "fromReal",
          "type": "bool"
        }
      ]
    },
    {
      "name": "proposeEvent",
      "discriminator": [
        52,
        189,
        8,
        25,
        47,
        73,
        62,
        229
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true
        },
        {
          "name": "index",
          "writable": true
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "proposer"
              }
            ]
          }
        },
        {
          "name": "proposer",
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
          "name": "question",
          "type": "string"
        },
        {
          "name": "outcomeNames",
          "type": {
            "vec": "string"
          }
        },
        {
          "name": "rule",
          "type": "string"
        },
        {
          "name": "source",
          "type": "string"
        },
        {
          "name": "deadlineSec",
          "type": "u64"
        },
        {
          "name": "category",
          "type": "u8"
        },
        {
          "name": "terms",
          "type": {
            "defined": {
              "name": "openingTerms"
            }
          }
        }
      ]
    },
    {
      "name": "proposeMarket",
      "discriminator": [
        39,
        201,
        255,
        2,
        194,
        181,
        58,
        105
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true
        },
        {
          "name": "index",
          "writable": true
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "proposer"
              }
            ]
          }
        },
        {
          "name": "proposer",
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
          "name": "eventIds",
          "type": {
            "vec": "u64"
          }
        }
      ]
    },
    {
      "name": "proposeOwner",
      "discriminator": [
        90,
        57,
        141,
        110,
        196,
        241,
        172,
        39
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "newOwner",
          "type": {
            "option": "pubkey"
          }
        }
      ]
    },
    {
      "name": "redeem",
      "discriminator": [
        184,
        12,
        86,
        149,
        70,
        196,
        97,
        225
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger"
          ]
        }
      ],
      "args": [
        {
          "name": "asset",
          "type": {
            "defined": {
              "name": "asset"
            }
          }
        },
        {
          "name": "mask",
          "type": "u8"
        },
        {
          "name": "amount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "refreshReferencePyth",
      "discriminator": [
        192,
        122,
        27,
        109,
        205,
        50,
        111,
        178
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "priceUpdate"
        }
      ],
      "args": []
    },
    {
      "name": "rejectProposal",
      "discriminator": [
        114,
        162,
        164,
        82,
        191,
        11,
        102,
        25
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "index",
          "writable": true
        },
        {
          "name": "proposerUser",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "proposal.proposer",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "proposer",
          "writable": true
        },
        {
          "name": "caller",
          "signer": true
        }
      ],
      "args": [
        {
          "name": "forfeitBond",
          "type": "bool"
        }
      ]
    },
    {
      "name": "removeLiquidity",
      "discriminator": [
        80,
        85,
        209,
        72,
        24,
        206,
        177,
        108
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "pool",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  111,
                  111,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "pool.id",
                "account": "pool"
              }
            ]
          }
        },
        {
          "name": "position",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  111,
                  115,
                  105,
                  116,
                  105,
                  111,
                  110
                ]
              },
              {
                "kind": "account",
                "path": "pool.id",
                "account": "pool"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "optional": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "ledger.marketId",
                "account": "ledger"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "position",
            "ledger"
          ]
        }
      ],
      "args": [
        {
          "name": "liquidity",
          "type": "u128"
        },
        {
          "name": "min0",
          "type": "u128"
        },
        {
          "name": "min1",
          "type": "u128"
        }
      ]
    },
    {
      "name": "repay",
      "discriminator": [
        234,
        103,
        67,
        82,
        208,
        234,
        219,
        166
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "payer"
              }
            ]
          }
        },
        {
          "name": "loan",
          "writable": true
        },
        {
          "name": "payer",
          "signer": true
        }
      ],
      "args": [
        {
          "name": "maxAmount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "reportOutcome",
      "discriminator": [
        12,
        250,
        114,
        172,
        2,
        7,
        2,
        36
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "event",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  101,
                  118,
                  101,
                  110,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "event.id",
                "account": "event"
              }
            ]
          }
        },
        {
          "name": "caller",
          "signer": true
        }
      ],
      "args": [
        {
          "name": "outcome",
          "type": "u8"
        },
        {
          "name": "evidence",
          "type": "string"
        }
      ]
    },
    {
      "name": "reportReference",
      "discriminator": [
        49,
        123,
        194,
        140,
        93,
        108,
        159,
        132
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "caller",
          "signer": true
        }
      ],
      "args": [
        {
          "name": "price",
          "type": "u128"
        },
        {
          "name": "observedAt",
          "type": "u64"
        }
      ]
    },
    {
      "name": "rootDeposit",
      "discriminator": [
        113,
        123,
        116,
        14,
        9,
        206,
        157,
        105
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "share",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  114,
                  111,
                  111,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger",
            "share"
          ]
        }
      ],
      "args": [
        {
          "name": "sol",
          "type": "u128"
        },
        {
          "name": "usdc",
          "type": "u128"
        },
        {
          "name": "minShares",
          "type": "u128"
        }
      ]
    },
    {
      "name": "rootWithdraw",
      "discriminator": [
        208,
        154,
        67,
        193,
        27,
        214,
        31,
        36
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "share",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  114,
                  111,
                  111,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger",
            "share"
          ]
        }
      ],
      "args": [
        {
          "name": "shares",
          "type": "u128"
        },
        {
          "name": "minSolOut",
          "type": {
            "vec": "u128"
          }
        },
        {
          "name": "minUsdcOut",
          "type": {
            "vec": "u128"
          }
        }
      ]
    },
    {
      "name": "seedWithdraw",
      "discriminator": [
        22,
        64,
        113,
        115,
        247,
        120,
        46,
        174
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "pledge",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  101,
                  100,
                  103,
                  101
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "writable": true,
          "signer": true,
          "relations": [
            "pledge",
            "ledger"
          ]
        }
      ],
      "args": [
        {
          "name": "shares",
          "type": {
            "option": "u128"
          }
        },
        {
          "name": "minSolOut",
          "type": {
            "vec": "u128"
          }
        },
        {
          "name": "minUsdcOut",
          "type": {
            "vec": "u128"
          }
        }
      ]
    },
    {
      "name": "setDefaultPriceConfig",
      "discriminator": [
        172,
        166,
        130,
        115,
        161,
        125,
        131,
        43
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "cfg",
          "type": {
            "defined": {
              "name": "marketPriceCfg"
            }
          }
        }
      ]
    },
    {
      "name": "setDefaultTier",
      "discriminator": [
        7,
        6,
        96,
        68,
        44,
        68,
        134,
        110
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "tier",
          "type": "u8"
        },
        {
          "name": "config",
          "type": {
            "defined": {
              "name": "tierConfig"
            }
          }
        }
      ]
    },
    {
      "name": "setDemoRecord",
      "discriminator": [
        24,
        226,
        166,
        157,
        250,
        106,
        255,
        59
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "record",
          "type": "string"
        }
      ]
    },
    {
      "name": "setDisputeWindow",
      "discriminator": [
        125,
        232,
        78,
        47,
        233,
        47,
        47,
        237
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "disputeWindowSec",
          "type": "u64"
        }
      ]
    },
    {
      "name": "setGuardian",
      "discriminator": [
        147,
        243,
        50,
        121,
        154,
        164,
        50,
        30
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "guardian",
          "type": {
            "option": "pubkey"
          }
        }
      ]
    },
    {
      "name": "setLendingParams",
      "discriminator": [
        91,
        182,
        136,
        55,
        102,
        68,
        86,
        84
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "params",
          "type": {
            "defined": {
              "name": "lendingParams"
            }
          }
        }
      ]
    },
    {
      "name": "setListed",
      "discriminator": [
        64,
        164,
        204,
        255,
        84,
        66,
        15,
        191
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "listed",
          "type": "bool"
        }
      ]
    },
    {
      "name": "setLookupTable",
      "discriminator": [
        235,
        249,
        109,
        59,
        171,
        208,
        117,
        65
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "table",
          "type": "pubkey"
        }
      ]
    },
    {
      "name": "setMarketParams",
      "discriminator": [
        131,
        124,
        191,
        102,
        22,
        237,
        251,
        58
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "params",
          "type": {
            "defined": {
              "name": "marketParams"
            }
          }
        }
      ]
    },
    {
      "name": "setMarketPriceConfig",
      "discriminator": [
        79,
        88,
        126,
        128,
        0,
        234,
        214,
        224
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "cfg",
          "type": {
            "defined": {
              "name": "marketPriceCfg"
            }
          }
        }
      ]
    },
    {
      "name": "setParams",
      "discriminator": [
        27,
        234,
        178,
        52,
        147,
        2,
        187,
        141
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "params",
          "type": {
            "defined": {
              "name": "params"
            }
          }
        }
      ]
    },
    {
      "name": "setReferenceConfig",
      "discriminator": [
        179,
        247,
        154,
        82,
        175,
        181,
        38,
        201
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "config",
          "type": {
            "defined": {
              "name": "referenceConfig"
            }
          }
        }
      ]
    },
    {
      "name": "setReporter",
      "discriminator": [
        85,
        106,
        154,
        18,
        252,
        50,
        144,
        189
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "reporter",
          "type": {
            "option": "pubkey"
          }
        }
      ]
    },
    {
      "name": "setTierConfig",
      "discriminator": [
        15,
        36,
        240,
        254,
        34,
        225,
        56,
        107
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "tier",
          "type": "u8"
        },
        {
          "name": "config",
          "type": {
            "defined": {
              "name": "tierConfig"
            }
          }
        }
      ]
    },
    {
      "name": "setTierFrozen",
      "discriminator": [
        138,
        148,
        144,
        149,
        160,
        241,
        115,
        30
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "tier",
          "type": "u8"
        },
        {
          "name": "frozen",
          "type": "bool"
        }
      ]
    },
    {
      "name": "settleOrders",
      "discriminator": [
        145,
        186,
        137,
        203,
        202,
        74,
        94,
        239
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "book",
          "writable": true
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger"
          ]
        }
      ],
      "args": []
    },
    {
      "name": "settleProposal",
      "discriminator": [
        118,
        224,
        98,
        222,
        158,
        20,
        205,
        190
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "index",
          "writable": true
        },
        {
          "name": "proposerUser",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "proposal.proposer",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "proposer",
          "writable": true
        },
        {
          "name": "caller",
          "signer": true
        }
      ],
      "args": []
    },
    {
      "name": "split",
      "discriminator": [
        124,
        189,
        27,
        43,
        216,
        40,
        147,
        66
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger"
          ]
        }
      ],
      "args": [
        {
          "name": "asset",
          "type": {
            "defined": {
              "name": "asset"
            }
          }
        },
        {
          "name": "fromMask",
          "type": "u8"
        },
        {
          "name": "toMasks",
          "type": "bytes"
        },
        {
          "name": "amount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "supply",
      "discriminator": [
        81,
        67,
        116,
        61,
        250,
        209,
        5,
        198
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "deposit",
          "writable": true
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "deposit"
          ]
        }
      ],
      "args": [
        {
          "name": "amount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "swap",
      "discriminator": [
        248,
        198,
        158,
        145,
        225,
        117,
        135,
        200
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "optional": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "pool",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  111,
                  111,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "pool.id",
                "account": "pool"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "optional": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "ledger.marketId",
                "account": "ledger"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger"
          ]
        }
      ],
      "args": [
        {
          "name": "zeroForOne",
          "type": "bool"
        },
        {
          "name": "amountIn",
          "type": "u128"
        },
        {
          "name": "minOut",
          "type": "u128"
        }
      ]
    },
    {
      "name": "topUpProposal",
      "discriminator": [
        240,
        93,
        102,
        37,
        207,
        88,
        255,
        16
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "payer",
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
          "name": "lamports",
          "type": "u64"
        }
      ]
    },
    {
      "name": "transferVerse",
      "discriminator": [
        36,
        142,
        174,
        227,
        168,
        15,
        245,
        153
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "from",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "from.marketId",
                "account": "ledger"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "to",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "to.marketId",
                "account": "ledger"
              },
              {
                "kind": "account",
                "path": "to.owner",
                "account": "ledger"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "from"
          ]
        }
      ],
      "args": [
        {
          "name": "asset",
          "type": {
            "defined": {
              "name": "asset"
            }
          }
        },
        {
          "name": "mask",
          "type": "u8"
        },
        {
          "name": "amount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "unpause",
      "discriminator": [
        169,
        144,
        4,
        38,
        10,
        141,
        188,
        255
      ],
      "accounts": [
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "config"
          ]
        }
      ],
      "args": [
        {
          "name": "flags",
          "type": "u32"
        },
        {
          "name": "liquidationGraceSec",
          "type": {
            "option": "u64"
          }
        }
      ]
    },
    {
      "name": "withdraw",
      "discriminator": [
        183,
        18,
        70,
        156,
        148,
        109,
        161,
        34
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "to",
          "writable": true
        },
        {
          "name": "vault",
          "writable": true
        },
        {
          "name": "owner",
          "signer": true
        },
        {
          "name": "tokenProgram",
          "address": "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
        }
      ],
      "args": [
        {
          "name": "amount",
          "type": {
            "option": "u128"
          }
        }
      ]
    },
    {
      "name": "withdrawCollateral",
      "discriminator": [
        115,
        135,
        168,
        106,
        139,
        214,
        138,
        150
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "ledger",
          "writable": true,
          "optional": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  101,
                  100,
                  103,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "loan",
          "writable": true
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "ledger",
            "loan"
          ]
        }
      ],
      "args": [
        {
          "name": "piece",
          "type": {
            "defined": {
              "name": "collateralKey"
            }
          }
        },
        {
          "name": "amount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "withdrawInsurance",
      "discriminator": [
        201,
        133,
        145,
        118,
        235,
        89,
        90,
        189
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "signer": true
        }
      ],
      "args": [
        {
          "name": "tier",
          "type": "u8"
        },
        {
          "name": "amount",
          "type": "u128"
        }
      ]
    },
    {
      "name": "withdrawPledge",
      "discriminator": [
        87,
        206,
        176,
        206,
        78,
        59,
        5,
        98
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "proposal",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  111,
                  112,
                  111,
                  115,
                  97,
                  108
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              }
            ]
          }
        },
        {
          "name": "pledge",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  101,
                  100,
                  103,
                  101
                ]
              },
              {
                "kind": "account",
                "path": "proposal.id",
                "account": "proposal"
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "owner",
          "writable": true,
          "signer": true,
          "relations": [
            "pledge"
          ]
        }
      ],
      "args": [
        {
          "name": "sol",
          "type": {
            "option": "u128"
          }
        },
        {
          "name": "usdc",
          "type": {
            "option": "u128"
          }
        }
      ]
    },
    {
      "name": "withdrawSupply",
      "discriminator": [
        64,
        146,
        255,
        84,
        160,
        188,
        49,
        55
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "user",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  117,
                  115,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "deposit",
          "writable": true
        },
        {
          "name": "owner",
          "signer": true,
          "relations": [
            "deposit"
          ]
        }
      ],
      "args": [
        {
          "name": "amount",
          "type": {
            "option": "u128"
          }
        }
      ]
    },
    {
      "name": "writeOffBadDebt",
      "discriminator": [
        166,
        5,
        239,
        3,
        173,
        87,
        155,
        155
      ],
      "accounts": [
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "market",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  114,
                  107,
                  101,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "market.id",
                "account": "market"
              }
            ]
          }
        },
        {
          "name": "loan",
          "writable": true
        },
        {
          "name": "caller",
          "signer": true
        }
      ],
      "args": []
    }
  ],
  "accounts": [
    {
      "name": "book",
      "discriminator": [
        121,
        34,
        121,
        35,
        91,
        62,
        85,
        222
      ]
    },
    {
      "name": "config",
      "discriminator": [
        155,
        12,
        170,
        224,
        30,
        250,
        204,
        130
      ]
    },
    {
      "name": "deposit",
      "discriminator": [
        148,
        146,
        121,
        66,
        207,
        173,
        21,
        227
      ]
    },
    {
      "name": "event",
      "discriminator": [
        125,
        192,
        125,
        158,
        9,
        115,
        152,
        233
      ]
    },
    {
      "name": "ledger",
      "discriminator": [
        43,
        41,
        21,
        213,
        180,
        176,
        95,
        32
      ]
    },
    {
      "name": "loan",
      "discriminator": [
        20,
        195,
        70,
        117,
        165,
        227,
        182,
        1
      ]
    },
    {
      "name": "market",
      "discriminator": [
        219,
        190,
        213,
        55,
        0,
        227,
        198,
        154
      ]
    },
    {
      "name": "pledge",
      "discriminator": [
        161,
        197,
        121,
        46,
        99,
        75,
        169,
        131
      ]
    },
    {
      "name": "pool",
      "discriminator": [
        241,
        154,
        109,
        4,
        17,
        177,
        109,
        188
      ]
    },
    {
      "name": "position",
      "discriminator": [
        170,
        188,
        143,
        228,
        122,
        64,
        247,
        208
      ]
    },
    {
      "name": "proposal",
      "discriminator": [
        26,
        94,
        189,
        187,
        116,
        136,
        53,
        33
      ]
    },
    {
      "name": "proposalIndex",
      "discriminator": [
        83,
        97,
        143,
        58,
        176,
        46,
        177,
        195
      ]
    },
    {
      "name": "rootShare",
      "discriminator": [
        50,
        35,
        78,
        110,
        214,
        136,
        236,
        227
      ]
    },
    {
      "name": "userAccount",
      "discriminator": [
        211,
        33,
        136,
        16,
        186,
        110,
        242,
        127
      ]
    }
  ],
  "errors": [
    {
      "code": 6000,
      "name": "arithmeticOverflow"
    },
    {
      "code": 6001,
      "name": "arithmeticUnderflow"
    },
    {
      "code": 6002,
      "name": "zeroAmount"
    },
    {
      "code": 6003,
      "name": "zeroPrice"
    },
    {
      "code": 6004,
      "name": "zeroValue"
    },
    {
      "code": 6005,
      "name": "lengthMismatch"
    },
    {
      "code": 6006,
      "name": "emptyText"
    },
    {
      "code": 6007,
      "name": "textTooLong"
    },
    {
      "code": 6008,
      "name": "emptyBatch"
    },
    {
      "code": 6009,
      "name": "tooManyIds"
    },
    {
      "code": 6010,
      "name": "badLimit"
    },
    {
      "code": 6011,
      "name": "mathError"
    },
    {
      "code": 6012,
      "name": "notOwner"
    },
    {
      "code": 6013,
      "name": "notGuardian"
    },
    {
      "code": 6014,
      "name": "notPendingOwner"
    },
    {
      "code": 6015,
      "name": "noPendingOwner"
    },
    {
      "code": 6016,
      "name": "notReporter"
    },
    {
      "code": 6017,
      "name": "notProposer"
    },
    {
      "code": 6018,
      "name": "notMaker"
    },
    {
      "code": 6019,
      "name": "guardianCannotPauseExit"
    },
    {
      "code": 6020,
      "name": "emptyPauseFlags"
    },
    {
      "code": 6021,
      "name": "paused"
    },
    {
      "code": 6022,
      "name": "liquidationGrace"
    },
    {
      "code": 6023,
      "name": "wrongAccount"
    },
    {
      "code": 6024,
      "name": "wrongMint"
    },
    {
      "code": 6025,
      "name": "wrongAsset"
    },
    {
      "code": 6026,
      "name": "alreadyInitialized"
    },
    {
      "code": 6027,
      "name": "invalidMask"
    },
    {
      "code": 6028,
      "name": "invalidWorld"
    },
    {
      "code": 6029,
      "name": "invalidOutcome"
    },
    {
      "code": 6030,
      "name": "deadVerse"
    },
    {
      "code": 6031,
      "name": "noTokenForRoot"
    },
    {
      "code": 6032,
      "name": "notCollapsed"
    },
    {
      "code": 6033,
      "name": "notStrictSubset"
    },
    {
      "code": 6034,
      "name": "notDisjoint"
    },
    {
      "code": 6035,
      "name": "doesNotCover"
    },
    {
      "code": 6036,
      "name": "emptyPartition"
    },
    {
      "code": 6037,
      "name": "badEventCount"
    },
    {
      "code": 6038,
      "name": "duplicateEvent"
    },
    {
      "code": 6039,
      "name": "eventNotOpen"
    },
    {
      "code": 6040,
      "name": "eventNotInScenario"
    },
    {
      "code": 6041,
      "name": "eventAlreadyResolved"
    },
    {
      "code": 6042,
      "name": "tooManyWorlds"
    },
    {
      "code": 6043,
      "name": "tooManyScenarios"
    },
    {
      "code": 6044,
      "name": "unknownEvent"
    },
    {
      "code": 6045,
      "name": "unknownScenario"
    },
    {
      "code": 6046,
      "name": "insufficientBalance"
    },
    {
      "code": 6047,
      "name": "ledgerFull"
    },
    {
      "code": 6048,
      "name": "seedCoverage"
    },
    {
      "code": 6049,
      "name": "selfTransfer"
    },
    {
      "code": 6050,
      "name": "notBinary"
    },
    {
      "code": 6051,
      "name": "alreadyFinalized"
    },
    {
      "code": 6052,
      "name": "noOpenProposal"
    },
    {
      "code": 6053,
      "name": "disputeWindowOver"
    },
    {
      "code": 6054,
      "name": "disputeWindowNotOver"
    },
    {
      "code": 6055,
      "name": "evidenceTooLong"
    },
    {
      "code": 6056,
      "name": "wrongTarget"
    },
    {
      "code": 6057,
      "name": "eventDeciding"
    },
    {
      "code": 6058,
      "name": "marketsMissing"
    },
    {
      "code": 6059,
      "name": "unknownPool"
    },
    {
      "code": 6060,
      "name": "unsupportedPair"
    },
    {
      "code": 6061,
      "name": "differentScenarios"
    },
    {
      "code": 6062,
      "name": "notVerseToken"
    },
    {
      "code": 6063,
      "name": "noSpotPool"
    },
    {
      "code": 6064,
      "name": "poolNotInitialized"
    },
    {
      "code": 6065,
      "name": "tooLittleReceived"
    },
    {
      "code": 6066,
      "name": "tooLittleLiquidity"
    },
    {
      "code": 6067,
      "name": "noPosition"
    },
    {
      "code": 6068,
      "name": "scenarioHalted"
    },
    {
      "code": 6069,
      "name": "poolError"
    },
    {
      "code": 6070,
      "name": "orderTooSmall"
    },
    {
      "code": 6071,
      "name": "orderValueTooSmall"
    },
    {
      "code": 6072,
      "name": "expiryInPast"
    },
    {
      "code": 6073,
      "name": "tooManyOpenOrders"
    },
    {
      "code": 6074,
      "name": "orderNotOpen"
    },
    {
      "code": 6075,
      "name": "amountExceedsRemaining"
    },
    {
      "code": 6076,
      "name": "orderExpired"
    },
    {
      "code": 6077,
      "name": "staleOrder"
    },
    {
      "code": 6078,
      "name": "priceBeyondLimit"
    },
    {
      "code": 6079,
      "name": "bookFull"
    },
    {
      "code": 6080,
      "name": "badSellMask"
    },
    {
      "code": 6081,
      "name": "tooManyFills"
    },
    {
      "code": 6082,
      "name": "badPlan"
    },
    {
      "code": 6083,
      "name": "planOrderMismatch"
    },
    {
      "code": 6084,
      "name": "insufficientOutput"
    },
    {
      "code": 6085,
      "name": "insufficientDeposit"
    },
    {
      "code": 6086,
      "name": "notCollateral"
    },
    {
      "code": 6087,
      "name": "tooManyCollateralTokens"
    },
    {
      "code": 6088,
      "name": "insufficientCollateral"
    },
    {
      "code": 6089,
      "name": "insufficientSupply"
    },
    {
      "code": 6090,
      "name": "insufficientLiquidity"
    },
    {
      "code": 6091,
      "name": "insufficientRepayment"
    },
    {
      "code": 6092,
      "name": "insufficientInsurance"
    },
    {
      "code": 6093,
      "name": "utilizationCap"
    },
    {
      "code": 6094,
      "name": "borrowCapExceeded"
    },
    {
      "code": 6095,
      "name": "belowMinLoan"
    },
    {
      "code": 6096,
      "name": "dustDebtLeft"
    },
    {
      "code": 6097,
      "name": "unhealthy"
    },
    {
      "code": 6098,
      "name": "notLiquidatable"
    },
    {
      "code": 6099,
      "name": "aboveCloseFactor"
    },
    {
      "code": 6100,
      "name": "liquidationTooSmall"
    },
    {
      "code": 6101,
      "name": "priceUnavailable"
    },
    {
      "code": 6102,
      "name": "marketFrozen"
    },
    {
      "code": 6103,
      "name": "marketNotFrozen"
    },
    {
      "code": 6104,
      "name": "marketWipedOut"
    },
    {
      "code": 6105,
      "name": "insuranceLocked"
    },
    {
      "code": 6106,
      "name": "noDebt"
    },
    {
      "code": 6107,
      "name": "stillCollateralized"
    },
    {
      "code": 6108,
      "name": "minOutRequired"
    },
    {
      "code": 6109,
      "name": "minOutWithoutCash"
    },
    {
      "code": 6110,
      "name": "cashOutBelowMin"
    },
    {
      "code": 6111,
      "name": "cashOutUnpricesWorld"
    },
    {
      "code": 6112,
      "name": "invalidTierConfig"
    },
    {
      "code": 6113,
      "name": "invalidLiquidationBonus"
    },
    {
      "code": 6114,
      "name": "invalidLendingParams"
    },
    {
      "code": 6115,
      "name": "lltvDecreaseWithDebt"
    },
    {
      "code": 6116,
      "name": "priceConfigLocked"
    },
    {
      "code": 6117,
      "name": "badPriceConfig"
    },
    {
      "code": 6118,
      "name": "referenceMissing"
    },
    {
      "code": 6119,
      "name": "referenceNotConfigured"
    },
    {
      "code": 6120,
      "name": "referenceStale"
    },
    {
      "code": 6121,
      "name": "referenceDeviation"
    },
    {
      "code": 6122,
      "name": "referenceGuard"
    },
    {
      "code": 6123,
      "name": "impliedSpotUnknown"
    },
    {
      "code": 6124,
      "name": "badReference"
    },
    {
      "code": 6125,
      "name": "badReferenceConfig"
    },
    {
      "code": 6126,
      "name": "priceOutOfRange"
    },
    {
      "code": 6127,
      "name": "badPythAccount"
    },
    {
      "code": 6128,
      "name": "notReferenceReporter"
    },
    {
      "code": 6129,
      "name": "tooFewShares"
    },
    {
      "code": 6130,
      "name": "noDeposits"
    },
    {
      "code": 6131,
      "name": "seedLocked"
    },
    {
      "code": 6132,
      "name": "notSeeded"
    },
    {
      "code": 6133,
      "name": "withdrawExceedsAvailable"
    },
    {
      "code": 6134,
      "name": "depositTooSmall"
    },
    {
      "code": 6135,
      "name": "badMarketParams"
    },
    {
      "code": 6136,
      "name": "badCategory"
    },
    {
      "code": 6137,
      "name": "badTerms"
    },
    {
      "code": 6138,
      "name": "badDates"
    },
    {
      "code": 6139,
      "name": "deadlineTooSoon"
    },
    {
      "code": 6140,
      "name": "unknownProposal"
    },
    {
      "code": 6141,
      "name": "proposalExists"
    },
    {
      "code": 6142,
      "name": "proposalClosed"
    },
    {
      "code": 6143,
      "name": "proposalAlreadyOpen"
    },
    {
      "code": 6144,
      "name": "notApproved"
    },
    {
      "code": 6145,
      "name": "tooManyActiveProposals"
    },
    {
      "code": 6146,
      "name": "tooManyPledges"
    },
    {
      "code": 6147,
      "name": "tooManyProposals"
    },
    {
      "code": 6148,
      "name": "pledgeTooSmall"
    },
    {
      "code": 6149,
      "name": "insufficientPledge"
    },
    {
      "code": 6150,
      "name": "noPledge"
    },
    {
      "code": 6151,
      "name": "hasPledges"
    },
    {
      "code": 6152,
      "name": "goalNotReached"
    },
    {
      "code": 6153,
      "name": "noticePeriod"
    },
    {
      "code": 6154,
      "name": "marketExists"
    },
    {
      "code": 6155,
      "name": "notListed"
    },
    {
      "code": 6156,
      "name": "duplicateListed"
    },
    {
      "code": 6157,
      "name": "eventResolved"
    },
    {
      "code": 6158,
      "name": "referenceDiverges"
    },
    {
      "code": 6159,
      "name": "externalDisagrees"
    },
    {
      "code": 6160,
      "name": "anchorsDisagree"
    },
    {
      "code": 6161,
      "name": "noReferenceMarket"
    },
    {
      "code": 6162,
      "name": "tooThin"
    },
    {
      "code": 6163,
      "name": "seedDepthFloor"
    },
    {
      "code": 6164,
      "name": "depositRequired"
    },
    {
      "code": 6165,
      "name": "notOpen"
    },
    {
      "code": 6166,
      "name": "alreadyOpen"
    },
    {
      "code": 6167,
      "name": "referenceUnavailable"
    },
    {
      "code": 6168,
      "name": "accountNotEmpty"
    },
    {
      "code": 6169,
      "name": "bookNotLoaded"
    },
    {
      "code": 6170,
      "name": "badAccountData"
    }
  ],
  "types": [
    {
      "name": "ammState",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "reserve0",
            "type": "u128"
          },
          {
            "name": "reserve1",
            "type": "u128"
          },
          {
            "name": "liquidity",
            "type": "u128"
          },
          {
            "name": "feeGrowth0X128",
            "type": {
              "array": [
                "u64",
                4
              ]
            }
          },
          {
            "name": "feeGrowth1X128",
            "type": {
              "array": [
                "u64",
                4
              ]
            }
          },
          {
            "name": "fees0",
            "type": "u128"
          },
          {
            "name": "fees1",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "asset",
      "docs": [
        "The two real assets. `Sol` is the volatile one (wNEAR on NEAR), `Usdc` the dollar."
      ],
      "type": {
        "kind": "enum",
        "variants": [
          {
            "name": "sol"
          },
          {
            "name": "usdc"
          }
        ]
      }
    },
    {
      "name": "assetCfg",
      "docs": [
        "An SPL mint the program accepts, and the program's token account for it."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "mint",
            "type": "pubkey"
          },
          {
            "name": "vault",
            "type": "pubkey"
          },
          {
            "name": "symbol",
            "type": "string"
          },
          {
            "name": "decimals",
            "type": "u8"
          }
        ]
      }
    },
    {
      "name": "betweenPool",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "mask0",
            "type": "u8"
          },
          {
            "name": "mask1",
            "type": "u8"
          },
          {
            "name": "poolId",
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "book",
      "docs": [
        "The orders on one verse (`market`, `mask`)."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "marketId",
            "type": "u64"
          },
          {
            "name": "mask",
            "type": "u8"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "nextSeq",
            "type": "u32"
          },
          {
            "name": "orders",
            "type": {
              "vec": {
                "defined": {
                  "name": "order"
                }
              }
            }
          }
        ]
      }
    },
    {
      "name": "collateralKey",
      "docs": [
        "Collateral piece: a real asset (counts in every world) or a live verse token of the market."
      ],
      "type": {
        "kind": "enum",
        "variants": [
          {
            "name": "real",
            "fields": [
              {
                "defined": {
                  "name": "asset"
                }
              }
            ]
          },
          {
            "name": "verse",
            "fields": [
              {
                "name": "asset",
                "type": {
                  "defined": {
                    "name": "asset"
                  }
                }
              },
              {
                "name": "mask",
                "type": "u8"
              }
            ]
          }
        ]
      }
    },
    {
      "name": "collateralPiece",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "key",
            "type": {
              "defined": {
                "name": "collateralKey"
              }
            }
          },
          {
            "name": "amount",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "config",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "pendingOwner",
            "type": {
              "option": "pubkey"
            }
          },
          {
            "name": "guardian",
            "type": {
              "option": "pubkey"
            }
          },
          {
            "name": "reporter",
            "docs": [
              "The only account `report_outcome` accepts."
            ],
            "type": {
              "option": "pubkey"
            }
          },
          {
            "name": "assets",
            "docs": [
              "Index = `Asset::index()`."
            ],
            "type": {
              "array": [
                {
                  "defined": {
                    "name": "assetCfg"
                  }
                },
                2
              ]
            }
          },
          {
            "name": "params",
            "type": {
              "defined": {
                "name": "params"
              }
            }
          },
          {
            "name": "pause",
            "type": {
              "defined": {
                "name": "pauseState"
              }
            }
          },
          {
            "name": "lending",
            "type": {
              "defined": {
                "name": "lendingParams"
              }
            }
          },
          {
            "name": "defaultTiers",
            "docs": [
              "Index = `Tier::code()`: Normal, Safe, Bold."
            ],
            "type": {
              "array": [
                {
                  "defined": {
                    "name": "tierConfig"
                  }
                },
                3
              ]
            }
          },
          {
            "name": "defaultPrice",
            "type": {
              "defined": {
                "name": "marketPriceCfg"
              }
            }
          },
          {
            "name": "referenceConfig",
            "type": {
              "defined": {
                "name": "referenceConfig"
              }
            }
          },
          {
            "name": "reference",
            "type": {
              "defined": {
                "name": "referenceState"
              }
            }
          },
          {
            "name": "marketParams",
            "type": {
              "defined": {
                "name": "marketParams"
              }
            }
          },
          {
            "name": "eventCount",
            "type": "u64"
          },
          {
            "name": "marketCount",
            "type": "u64"
          },
          {
            "name": "poolCount",
            "type": "u64"
          },
          {
            "name": "proposalCount",
            "type": "u64"
          },
          {
            "name": "spotPool",
            "docs": [
              "0 = none."
            ],
            "type": "u64"
          },
          {
            "name": "demoRecord",
            "docs": [
              "The owner-set demo record (JSON), shown by the app."
            ],
            "type": "string"
          }
        ]
      }
    },
    {
      "name": "deposit",
      "docs": [
        "One account's supply in one tier of one market."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "marketId",
            "type": "u64"
          },
          {
            "name": "tier",
            "type": "u8"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "shares",
            "type": "u128"
          },
          {
            "name": "principal",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "event",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "id",
            "type": "u64"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "question",
            "type": "string"
          },
          {
            "name": "rule",
            "type": "string"
          },
          {
            "name": "outcomeNames",
            "type": {
              "vec": "string"
            }
          },
          {
            "name": "deadlineSec",
            "docs": [
              "Informational only."
            ],
            "type": "u64"
          },
          {
            "name": "proposedAtSec",
            "docs": [
              "0 if nothing was ever proposed; kept after a dispute."
            ],
            "type": "u64"
          },
          {
            "name": "proposedOutcome",
            "type": "u8"
          },
          {
            "name": "proposalOpen",
            "type": "bool"
          },
          {
            "name": "finalized",
            "type": "bool"
          },
          {
            "name": "outcome",
            "type": "u8"
          },
          {
            "name": "proposedBy",
            "type": {
              "defined": {
                "name": "proposedBy"
              }
            }
          },
          {
            "name": "evidence",
            "docs": [
              "The last report's evidence, at most `MAX_EVIDENCE_BYTES`."
            ],
            "type": "string"
          },
          {
            "name": "proposalId",
            "type": "u64"
          },
          {
            "name": "proposer",
            "type": {
              "option": "pubkey"
            }
          },
          {
            "name": "source",
            "type": "string"
          },
          {
            "name": "category",
            "type": "u8"
          },
          {
            "name": "marketIds",
            "docs": [
              "Markets using the event, in creation order."
            ],
            "type": {
              "vec": "u64"
            }
          },
          {
            "name": "liveProposals",
            "docs": [
              "Proposals still collecting pledges or waiting for review that use the event."
            ],
            "type": {
              "vec": "u64"
            }
          }
        ]
      }
    },
    {
      "name": "idleToken",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "asset",
            "type": {
              "defined": {
                "name": "asset"
              }
            }
          },
          {
            "name": "mask",
            "type": "u8"
          },
          {
            "name": "amount",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "ledger",
      "docs": [
        "One account's verse tokens in one market."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "marketId",
            "type": "u64"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "entries",
            "type": {
              "vec": {
                "defined": {
                  "name": "verseEntry"
                }
              }
            }
          }
        ]
      }
    },
    {
      "name": "lendMarket",
      "docs": [
        "The lending market of one tier."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "totalSupplyAssets",
            "type": "u128"
          },
          {
            "name": "totalSupplyShares",
            "type": "u128"
          },
          {
            "name": "totalBorrowAssets",
            "type": "u128"
          },
          {
            "name": "totalBorrowShares",
            "type": "u128"
          },
          {
            "name": "lastUpdate",
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "lendingParams",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "minLoan",
            "type": "u128"
          },
          {
            "name": "fullLiquidationHf",
            "type": "u128"
          },
          {
            "name": "smallLoan",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "loan",
      "docs": [
        "One account's loan in one tier of one market."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "marketId",
            "type": "u64"
          },
          {
            "name": "tier",
            "type": "u8"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "borrowShares",
            "type": "u128"
          },
          {
            "name": "pieces",
            "type": {
              "vec": {
                "defined": {
                  "name": "collateralPiece"
                }
              }
            }
          }
        ]
      }
    },
    {
      "name": "market",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "id",
            "type": "u64"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "eventIds",
            "type": {
              "vec": "u64"
            }
          },
          {
            "name": "outcomeCounts",
            "type": "bytes"
          },
          {
            "name": "worldCount",
            "type": "u8"
          },
          {
            "name": "possible",
            "docs": [
              "Worlds still possible; loses bits as events resolve, never 0."
            ],
            "type": "u8"
          },
          {
            "name": "resolutionCount",
            "docs": [
              "Events resolved so far; the order book's epoch."
            ],
            "type": "u8"
          },
          {
            "name": "resolvedEvents",
            "docs": [
              "Bit k: event k has resolved in this market."
            ],
            "type": "u8"
          },
          {
            "name": "haltedEvents",
            "docs": [
              "Bit k: event k has an open proposal. Any bit halts swaps, fills, borrowing and liquidation."
            ],
            "type": "u8"
          },
          {
            "name": "reserves",
            "docs": [
              "Real assets backing the market, index = `Asset::index()`."
            ],
            "type": {
              "array": [
                "u128",
                2
              ]
            }
          },
          {
            "name": "worldSupply",
            "docs": [
              "Supply of every verse token covering world w, per asset."
            ],
            "type": {
              "array": [
                {
                  "array": [
                    "u128",
                    8
                  ]
                },
                2
              ]
            }
          },
          {
            "name": "poolIds",
            "type": {
              "vec": "u64"
            }
          },
          {
            "name": "within",
            "docs": [
              "World pool id per world, 0 = none."
            ],
            "type": {
              "array": [
                "u64",
                8
              ]
            }
          },
          {
            "name": "between",
            "type": {
              "vec": {
                "defined": {
                  "name": "betweenPool"
                }
              }
            }
          },
          {
            "name": "priceCfg",
            "type": {
              "defined": {
                "name": "marketPriceCfg"
              }
            }
          },
          {
            "name": "tiers",
            "docs": [
              "Index = `Tier::code()`."
            ],
            "type": {
              "array": [
                {
                  "defined": {
                    "name": "tierBook"
                  }
                },
                3
              ]
            }
          },
          {
            "name": "listed",
            "type": "bool"
          },
          {
            "name": "origin",
            "type": {
              "defined": {
                "name": "marketOrigin"
              }
            }
          },
          {
            "name": "proposalId",
            "type": "u64"
          },
          {
            "name": "createdAtSec",
            "type": "u64"
          },
          {
            "name": "rootLp",
            "type": {
              "defined": {
                "name": "rootVault"
              }
            }
          },
          {
            "name": "seed",
            "type": {
              "option": {
                "defined": {
                  "name": "seedVault"
                }
              }
            }
          },
          {
            "name": "lookupTable",
            "docs": [
              "An address lookup table with the market's accounts, for the app's versioned transactions."
            ],
            "type": "pubkey"
          }
        ]
      }
    },
    {
      "name": "marketOrigin",
      "type": {
        "kind": "enum",
        "variants": [
          {
            "name": "owner"
          },
          {
            "name": "pledged"
          }
        ]
      }
    },
    {
      "name": "marketParams",
      "docs": [
        "The catalogue's parameters (proposals and pledges). See `catalog/`."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "bondNewEvent",
            "docs": [
              "Lamports."
            ],
            "type": "u64"
          },
          {
            "name": "bondMarket",
            "type": "u64"
          },
          {
            "name": "reserveBase",
            "type": "u64"
          },
          {
            "name": "reservePerWorld",
            "type": "u64"
          },
          {
            "name": "proposalTtlSec",
            "type": "u64"
          },
          {
            "name": "reviewTtlSec",
            "type": "u64"
          },
          {
            "name": "minPledgeWindowSec",
            "type": "u64"
          },
          {
            "name": "minMarketLifeSec",
            "type": "u64"
          },
          {
            "name": "noticeSec",
            "type": "u64"
          },
          {
            "name": "seedLockSec",
            "type": "u64"
          },
          {
            "name": "evictMinAgeSec",
            "type": "u64"
          },
          {
            "name": "spamFloorBps",
            "type": "u16"
          },
          {
            "name": "goalDepthUsdc",
            "type": "u128"
          },
          {
            "name": "minOpenDepthUsdc",
            "type": "u128"
          },
          {
            "name": "minGoalUsdc",
            "type": "u128"
          },
          {
            "name": "goalRoundUsdc",
            "type": "u128"
          },
          {
            "name": "betaBps",
            "type": "u16"
          },
          {
            "name": "oddsClampBps",
            "type": "u16"
          },
          {
            "name": "multABps",
            "type": {
              "array": [
                "u16",
                2
              ]
            }
          },
          {
            "name": "multBBps",
            "type": {
              "array": [
                "u16",
                2
              ]
            }
          },
          {
            "name": "anchors",
            "docs": [
              "The anchor markets (0 = none) whose prices a new market starts from."
            ],
            "type": {
              "array": [
                "u64",
                3
              ]
            }
          },
          {
            "name": "maxAnchorDivergenceBps",
            "type": "u16"
          },
          {
            "name": "maxReferenceDivergenceBps",
            "type": "u16"
          },
          {
            "name": "minReferenceDepthUsdc",
            "type": "u128"
          },
          {
            "name": "minReferenceOddsDepthUsdc",
            "type": "u128"
          },
          {
            "name": "requireExternal",
            "type": "bool"
          },
          {
            "name": "maxExternalDivergenceBps",
            "type": "u16"
          },
          {
            "name": "minPledgeUsdc",
            "type": "u128"
          },
          {
            "name": "minPledgeSol",
            "type": "u128"
          },
          {
            "name": "maxPledgesPerAccount",
            "type": "u8"
          },
          {
            "name": "maxActivePerAccount",
            "type": "u8"
          },
          {
            "name": "maxLivePerEvent",
            "type": "u8"
          },
          {
            "name": "seedDepthFloor",
            "type": "bool"
          }
        ]
      }
    },
    {
      "name": "marketPriceCfg",
      "docs": [
        "How a market's world prices may be used. See `prices.rs`."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "minAgeSec",
            "type": "u64"
          },
          {
            "name": "minDepth",
            "type": "u128"
          },
          {
            "name": "reference",
            "docs": [
              "Whether the outside SOL/USD reference gates this market."
            ],
            "type": "bool"
          },
          {
            "name": "maxDeviation",
            "type": "u128"
          },
          {
            "name": "maxHaircut",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "observationState",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "timestamp",
            "type": "u64"
          },
          {
            "name": "tickCumulative",
            "type": "i64"
          },
          {
            "name": "tick",
            "type": "i32"
          }
        ]
      }
    },
    {
      "name": "openRecord",
      "docs": [
        "What an opening froze; every pledger's shares and unused part follow from it."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "marketId",
            "type": "u64"
          },
          {
            "name": "openedAtSec",
            "type": "u64"
          },
          {
            "name": "sRef",
            "type": "u128"
          },
          {
            "name": "pledgedSol",
            "type": "u128"
          },
          {
            "name": "pledgedUsdc",
            "type": "u128"
          },
          {
            "name": "usedSol",
            "type": "u128"
          },
          {
            "name": "usedUsdc",
            "type": "u128"
          },
          {
            "name": "shares",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "openingTerms",
      "docs": [
        "A new event's opening shape: the odds of outcome 0 and each outcome's SOL price multiplier."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "odds0Bps",
            "type": "u16"
          },
          {
            "name": "multBps",
            "type": {
              "array": [
                "u16",
                2
              ]
            }
          }
        ]
      }
    },
    {
      "name": "order",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "id",
            "docs": [
              "`order_id(market, mask, seq)`."
            ],
            "type": "u64"
          },
          {
            "name": "maker",
            "type": "pubkey"
          },
          {
            "name": "side",
            "type": {
              "defined": {
                "name": "side"
              }
            }
          },
          {
            "name": "expirySec",
            "type": "u64"
          },
          {
            "name": "epoch",
            "type": "u8"
          },
          {
            "name": "price",
            "type": "u128"
          },
          {
            "name": "amount",
            "type": "u128"
          },
          {
            "name": "remaining",
            "type": "u128"
          },
          {
            "name": "escrow",
            "type": "u128"
          },
          {
            "name": "owedSol",
            "docs": [
              "What fills (and the refund of a closed bid) owe the maker, collected by `settle_orders`."
            ],
            "type": "u128"
          },
          {
            "name": "owedUsdc",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "params",
      "docs": [
        "Protocol parameters. Fees in pips (1e6 = 100%)."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "disputeWindowSec",
            "type": "u64"
          },
          {
            "name": "twapWindowSec",
            "type": "u64"
          },
          {
            "name": "feeBasePips",
            "type": "u32"
          },
          {
            "name": "feeCapPips",
            "type": "u32"
          }
        ]
      }
    },
    {
      "name": "pauseState",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "flags",
            "type": "u32"
          },
          {
            "name": "sinceSec",
            "type": "u64"
          },
          {
            "name": "liquidationsResumeAtSec",
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "planFill",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "orderId",
            "type": "u64"
          },
          {
            "name": "amount",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "pledge",
      "docs": [
        "One account's pledge to one proposal."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "proposalId",
            "type": "u64"
          },
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "sol",
            "type": "u128"
          },
          {
            "name": "usdc",
            "type": "u128"
          },
          {
            "name": "withdrawnShares",
            "type": "u128"
          },
          {
            "name": "unusedPaid",
            "type": "bool"
          }
        ]
      }
    },
    {
      "name": "pool",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "id",
            "type": "u64"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "marketId",
            "docs": [
              "0 for the spot pool."
            ],
            "type": "u64"
          },
          {
            "name": "kind",
            "type": {
              "defined": {
                "name": "poolKind"
              }
            }
          },
          {
            "name": "amm",
            "type": {
              "defined": {
                "name": "ammState"
              }
            }
          },
          {
            "name": "flowVolumes",
            "type": {
              "array": [
                "i128",
                8
              ]
            }
          },
          {
            "name": "flowCount",
            "type": "u64"
          },
          {
            "name": "twapNewest",
            "type": "u16"
          },
          {
            "name": "twap",
            "type": {
              "vec": {
                "defined": {
                  "name": "observationState"
                }
              }
            }
          },
          {
            "name": "rootPosition",
            "docs": [
              "The Root LP vault's position in this pool (world pools only)."
            ],
            "type": {
              "defined": {
                "name": "positionState"
              }
            }
          },
          {
            "name": "seedPosition",
            "docs": [
              "The seed vault's position in this pool."
            ],
            "type": {
              "defined": {
                "name": "positionState"
              }
            }
          }
        ]
      }
    },
    {
      "name": "poolKind",
      "type": {
        "kind": "enum",
        "variants": [
          {
            "name": "within",
            "fields": [
              {
                "name": "world",
                "type": "u8"
              }
            ]
          },
          {
            "name": "between",
            "fields": [
              {
                "name": "mask0",
                "type": "u8"
              },
              {
                "name": "mask1",
                "type": "u8"
              }
            ]
          },
          {
            "name": "spot"
          }
        ]
      }
    },
    {
      "name": "poolPlan",
      "docs": [
        "A pool the opening still has to create (`open_pools`), in creation order."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "kind",
            "type": {
              "defined": {
                "name": "poolKind"
              }
            }
          },
          {
            "name": "amount0",
            "type": "u128"
          },
          {
            "name": "amount1",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "position",
      "docs": [
        "One account's own liquidity in one pool."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "poolId",
            "type": "u64"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "position",
            "type": {
              "defined": {
                "name": "positionState"
              }
            }
          }
        ]
      }
    },
    {
      "name": "positionState",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "liquidity",
            "type": "u128"
          },
          {
            "name": "feeGrowth0LastX128",
            "type": {
              "array": [
                "u64",
                4
              ]
            }
          },
          {
            "name": "feeGrowth1LastX128",
            "type": {
              "array": [
                "u64",
                4
              ]
            }
          },
          {
            "name": "tokensOwed0",
            "type": "u128"
          },
          {
            "name": "tokensOwed1",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "proposal",
      "docs": [
        "A proposed market. Holds the proposer's bond and opening reserve as lamports on top of its rent."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "id",
            "type": "u64"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "kind",
            "type": {
              "defined": {
                "name": "proposalKind"
              }
            }
          },
          {
            "name": "status",
            "type": {
              "defined": {
                "name": "proposalStatus"
              }
            }
          },
          {
            "name": "voidReason",
            "type": {
              "defined": {
                "name": "voidReason"
              }
            }
          },
          {
            "name": "proposer",
            "type": "pubkey"
          },
          {
            "name": "eventIds",
            "docs": [
              "The market's events, ascending, zero-padded; a new event's id once it opens."
            ],
            "type": {
              "array": [
                "u64",
                3
              ]
            }
          },
          {
            "name": "worldCount",
            "type": "u8"
          },
          {
            "name": "category",
            "type": "u8"
          },
          {
            "name": "terms",
            "type": {
              "defined": {
                "name": "openingTerms"
              }
            }
          },
          {
            "name": "goal",
            "type": "u128"
          },
          {
            "name": "idealSol",
            "type": "u128"
          },
          {
            "name": "idealUsdc",
            "type": "u128"
          },
          {
            "name": "sHint",
            "docs": [
              "The SOL price the goal was set at."
            ],
            "type": "u128"
          },
          {
            "name": "beta",
            "type": "u128"
          },
          {
            "name": "seedLockSec",
            "type": "u64"
          },
          {
            "name": "createdAtSec",
            "type": "u64"
          },
          {
            "name": "approvedAtSec",
            "type": "u64"
          },
          {
            "name": "expiresAtSec",
            "type": "u64"
          },
          {
            "name": "openNotBeforeSec",
            "type": "u64"
          },
          {
            "name": "deadlineSec",
            "type": "u64"
          },
          {
            "name": "escrowSol",
            "type": "u128"
          },
          {
            "name": "escrowUsdc",
            "type": "u128"
          },
          {
            "name": "pledgers",
            "type": "u32"
          },
          {
            "name": "unusedOpen",
            "docs": [
              "Pledgers who have not taken their unused part since the opening."
            ],
            "type": "u32"
          },
          {
            "name": "bond",
            "docs": [
              "Lamports."
            ],
            "type": "u64"
          },
          {
            "name": "reserve",
            "type": "u64"
          },
          {
            "name": "open",
            "type": {
              "defined": {
                "name": "openRecord"
              }
            }
          },
          {
            "name": "pending",
            "type": {
              "vec": {
                "defined": {
                  "name": "poolPlan"
                }
              }
            }
          },
          {
            "name": "question",
            "type": "string"
          },
          {
            "name": "outcomeNames",
            "type": {
              "vec": "string"
            }
          },
          {
            "name": "rule",
            "type": "string"
          },
          {
            "name": "source",
            "type": "string"
          }
        ]
      }
    },
    {
      "name": "proposalIndex",
      "docs": [
        "The live proposal holding an event set (`[\"set\", e0, e1, e2]`) or a question (`[\"question\", sha256]`); 0 = none."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "proposalId",
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "proposalKind",
      "type": {
        "kind": "enum",
        "variants": [
          {
            "name": "newEvent"
          },
          {
            "name": "market"
          }
        ]
      }
    },
    {
      "name": "proposalStatus",
      "type": {
        "kind": "enum",
        "variants": [
          {
            "name": "review"
          },
          {
            "name": "pledging"
          },
          {
            "name": "opened"
          },
          {
            "name": "rejected"
          },
          {
            "name": "cancelled"
          },
          {
            "name": "expired"
          },
          {
            "name": "void"
          },
          {
            "name": "opening"
          }
        ]
      }
    },
    {
      "name": "proposedBy",
      "type": {
        "kind": "enum",
        "variants": [
          {
            "name": "nobody"
          },
          {
            "name": "admin"
          },
          {
            "name": "reporter"
          }
        ]
      }
    },
    {
      "name": "receive",
      "docs": [
        "How a liquidator takes the seized collateral."
      ],
      "type": {
        "kind": "enum",
        "variants": [
          {
            "name": "tokens"
          },
          {
            "name": "cash"
          }
        ]
      }
    },
    {
      "name": "referenceConfig",
      "docs": [
        "Where the outside SOL/USD reference may come from and how old it may be."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "enabled",
            "type": "bool"
          },
          {
            "name": "reporter",
            "docs": [
              "The account `report_reference` accepts, besides nobody."
            ],
            "type": {
              "option": "pubkey"
            }
          },
          {
            "name": "pythAccount",
            "docs": [
              "A Pyth `PriceUpdateV2` account (owned by the Pyth receiver) for SOL/USD; `refresh_reference_pyth` reads it."
            ],
            "type": {
              "option": "pubkey"
            }
          },
          {
            "name": "pythFeedId",
            "docs": [
              "The Pyth feed id the account must carry."
            ],
            "type": {
              "array": [
                "u8",
                32
              ]
            }
          },
          {
            "name": "maxSpreadBps",
            "type": "u32"
          },
          {
            "name": "maxResultDelaySec",
            "type": "u64"
          },
          {
            "name": "borrowMaxAgeSec",
            "type": "u64"
          },
          {
            "name": "liquidationMaxAgeSec",
            "type": "u64"
          },
          {
            "name": "minPrice",
            "type": "u128"
          },
          {
            "name": "maxPrice",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "referenceState",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "price",
            "type": "u128"
          },
          {
            "name": "observedAt",
            "type": "u64"
          },
          {
            "name": "storedAt",
            "type": "u64"
          },
          {
            "name": "source",
            "type": "u8"
          },
          {
            "name": "spreadBps",
            "docs": [
              "Pyth: the confidence interval as basis points of the price."
            ],
            "type": "u32"
          }
        ]
      }
    },
    {
      "name": "rootShare",
      "docs": [
        "One account's Root LP shares in one market."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "marketId",
            "type": "u64"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "shares",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "rootVault",
      "docs": [
        "Root LP: one share is a claim on `1 / supply` of every live world's vault position (in the pools) and of",
        "these idle tokens."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "supply",
            "type": "u128"
          },
          {
            "name": "solIdle",
            "type": {
              "array": [
                "u128",
                8
              ]
            }
          },
          {
            "name": "usdcIdle",
            "type": {
              "array": [
                "u128",
                8
              ]
            }
          }
        ]
      }
    },
    {
      "name": "seedVault",
      "docs": [
        "The pledgers' vault of a market opened from a proposal: positions in the pools (`Pool::seed_position`) and",
        "idle tokens. Shares are the pledges' values; they unlock at `unlock_at_sec`."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "proposalId",
            "type": "u64"
          },
          {
            "name": "supply",
            "type": "u128"
          },
          {
            "name": "unlockAtSec",
            "type": "u64"
          },
          {
            "name": "idle",
            "type": {
              "vec": {
                "defined": {
                  "name": "idleToken"
                }
              }
            }
          }
        ]
      }
    },
    {
      "name": "side",
      "type": {
        "kind": "enum",
        "variants": [
          {
            "name": "bid"
          },
          {
            "name": "ask"
          }
        ]
      }
    },
    {
      "name": "tierBook",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "market",
            "type": {
              "defined": {
                "name": "lendMarket"
              }
            }
          },
          {
            "name": "state",
            "type": {
              "defined": {
                "name": "tierState"
              }
            }
          },
          {
            "name": "borrowers",
            "docs": [
              "Accounts with debt in this tier."
            ],
            "type": "u32"
          }
        ]
      }
    },
    {
      "name": "tierConfig",
      "docs": [
        "One lending tier's terms. Ratios WAD, rates per second WAD."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "lltv",
            "type": "u128"
          },
          {
            "name": "borrowLtv",
            "type": "u128"
          },
          {
            "name": "liquidationBonus",
            "type": "u128"
          },
          {
            "name": "reserveFactor",
            "type": "u128"
          },
          {
            "name": "rateBase",
            "type": "u128"
          },
          {
            "name": "rateSlope1",
            "type": "u128"
          },
          {
            "name": "rateSlope2",
            "type": "u128"
          },
          {
            "name": "rateKink",
            "type": "u128"
          },
          {
            "name": "maxUtilization",
            "type": "u128"
          },
          {
            "name": "borrowCap",
            "docs": [
              "`u128::MAX` = no cap."
            ],
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "tierState",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "config",
            "type": {
              "defined": {
                "name": "tierConfig"
              }
            }
          },
          {
            "name": "frozen",
            "type": "bool"
          },
          {
            "name": "insurance",
            "type": "u128"
          },
          {
            "name": "badDebtCovered",
            "type": "u128"
          },
          {
            "name": "badDebtSocialized",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "userAccount",
      "docs": [
        "Per-user record: internal real balances and counters. NEAR's NEP-145 registration."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "real",
            "docs": [
              "Internal real balances (dust below one raw unit, seized real collateral, refunds); `withdraw` pays out."
            ],
            "type": {
              "array": [
                "u128",
                2
              ]
            }
          },
          {
            "name": "openOrders",
            "type": "u16"
          },
          {
            "name": "liveProposals",
            "type": "u8"
          },
          {
            "name": "pledges",
            "type": "u8"
          }
        ]
      }
    },
    {
      "name": "verseEntry",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "asset",
            "type": {
              "defined": {
                "name": "asset"
              }
            }
          },
          {
            "name": "mask",
            "type": "u8"
          },
          {
            "name": "amount",
            "type": "u128"
          }
        ]
      }
    },
    {
      "name": "voidReason",
      "type": {
        "kind": "enum",
        "variants": [
          {
            "name": "none"
          },
          {
            "name": "reviewTimeout"
          },
          {
            "name": "eventResolved"
          },
          {
            "name": "eventFull"
          },
          {
            "name": "marketExists"
          },
          {
            "name": "evicted"
          }
        ]
      }
    }
  ]
};
