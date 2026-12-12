# syntax=docker/dockerfile:1
FROM node:24-bookworm-slim AS development
WORKDIR /app
COPY package.json package-lock.json .npmrc ./
RUN npm ci --ignore-scripts
COPY . .
RUN npm run prepare
EXPOSE 5173
CMD ["npm", "run", "dev", "--", "--host", "0.0.0.0"]

FROM development AS builder
RUN BUILD_TARGET=node npm run build

FROM node:24-bookworm-slim AS runtime
WORKDIR /app
COPY --from=builder --chown=node:node /app/build ./build
COPY --from=builder --chown=node:node /app/package.json ./package.json
ENV NODE_ENV=production HOST=0.0.0.0 PORT=5173 BODY_SIZE_LIMIT=12M
USER node
EXPOSE 5173
CMD ["node", "build"]
