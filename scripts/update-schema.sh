#!/usr/bin/env bash
# Update the Product Hunt GraphQL schema via introspection.
#
# Usage:
#   ./scripts/update-schema.sh [ACCESS_TOKEN]
#
# If ACCESS_TOKEN is not provided, it will be read from the stored token file.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCHEMA_PATH="$SCRIPT_DIR/../crates/ph-cli-core/src/graphql/schema.graphql"
QUERIES_PATH="$SCRIPT_DIR/../crates/ph-cli-core/src/graphql/queries.graphql"

echo "=== Product Hunt GraphQL Schema Updater ==="
echo ""

# Get access token
TOKEN="${1:-}"
if [ -z "$TOKEN" ]; then
    TOKEN_FILE="$HOME/.config/ph-cli/token.toml"
    if [ -f "$TOKEN_FILE" ]; then
        TOKEN=$(grep 'access_token' "$TOKEN_FILE" | head -1 | sed 's/access_token *= *"\(.*\)"/\1/' | tr -d '"')
    fi
fi

if [ -z "$TOKEN" ]; then
    echo "Error: No access token found."
    echo ""
    echo "Options:"
    echo "  1. Run 'ph login' first to authenticate"
    echo "  2. Pass token as argument: ./scripts/update-schema.sh YOUR_TOKEN"
    echo "  3. Get a developer token from: https://www.producthunt.com/v2/oauth/applications"
    exit 1
fi

echo "Fetching schema from Product Hunt API..."

# Introspection query
INTROSPECTION_QUERY='{
  "__schema": {
    "queryType": { "name" },
    "mutationType": { "name" },
    "types": {
      "kind",
      "name",
      "description",
      "fields(includeDeprecated: true)": {
        "name",
        "description",
        "args": {
          "name",
          "description",
          "type": {
            "kind",
            "name",
            "ofType": {
              "kind",
              "name",
              "ofType": {
                "kind",
                "name",
                "ofType": {
                  "kind",
                  "name"
                }
              }
            }
          }
        },
        "type": {
          "kind",
          "name",
          "ofType": {
            "kind",
            "name",
            "ofType": {
              "kind",
              "name",
              "ofType": {
                "kind",
                "name"
              }
            }
          }
        }
      },
      "inputFields": {
        "name",
        "description",
        "type": {
          "kind",
          "name",
          "ofType": {
            "kind",
            "name",
            "ofType": {
              "kind",
              "name"
            }
          }
        }
      },
      "interfaces": {
        "kind",
        "name",
        "ofType": {
          "kind",
          "name"
        }
      },
      "enumValues(includeDeprecated: true)": {
        "name",
        "description"
      },
      "possibleTypes": {
        "kind",
        "name",
        "ofType": {
          "kind",
          "name"
        }
      }
    },
    "directives": {
      "name",
      "description",
      "locations",
      "args": {
        "name",
        "description",
        "type": {
          "kind",
          "name",
          "ofType": {
            "kind",
            "name"
          }
        }
      }
    }
  }
}'

# Fetch schema
RESPONSE=$(curl -s -X POST "https://api.producthunt.com/v2/api/graphql" \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer $TOKEN" \
  -d "{\"query\": $(echo "$INTROSPECTION_QUERY" | python3 -c 'import json,sys; print(json.dumps(sys.stdin.read()))')}" \
  --max-time 30)

# Check for errors
if echo "$RESPONSE" | python3 -c "import json,sys; d=json.load(sys.stdin); sys.exit(0 if d.get('data') else 1)" 2>/dev/null; then
    echo "Schema fetched successfully!"
    echo "Saving to: $SCHEMA_PATH"
    echo "$RESPONSE" | python3 -m json.tool > "${SCHEMA_PATH%.graphql}.json"
    
    # Convert JSON schema to SDL format if graphql-cli is available
    if command -v npx &>/dev/null; then
        echo "Converting to SDL format..."
        # Note: This requires a tool like @graphql-cli/introspection
        # For now, we keep the JSON version
        echo "JSON schema saved. SDL conversion requires additional tooling."
    fi
    
    echo ""
    echo "Done! Run 'cargo check' to verify the schema is compatible."
else
    echo "Error fetching schema:"
    echo "$RESPONSE" | python3 -m json.tool 2>/dev/null || echo "$RESPONSE"
    exit 1
fi
