# Glossary

The words this project uses in code and docs, what each one means, and the Vietnamese word used in the university report.

Mini PaaS is a single-node PaaS: it takes a Docker image, runs it as an application and routes HTTP traffic to it, including during a version switch. Words under _Avoid_ mean something else or are too vague; don't use them for the concept.

## Terms

| Term | Vietnamese (report) | Meaning | Avoid |
|---|---|---|---|
| **App** | Ứng dụng | A service deployed by the user, identified by a domain name (`Host`). An App has one or more Versions, of which at most one receives traffic. | service, project |
| **Version** | Phiên bản | A Docker image of an App, identified by its digest, not its tag, and running as one or more Replicas. Two deploys of the same tag with different digests are two different Versions. | release, build |
| **Replica** | Replica | One running container of a Version, reached by the Router at its IP on Docker's `bridge` network ([ADR 0002](../adr/0002-route-to-container-ip-on-bridge.md)). | backend, instance, upstream |
| **Deployment** | Lần triển khai | One deploy command for an App: pull the image, start the new Version, switch traffic if it becomes Ready. Recorded as one row in SQLite with status `running`, `succeeded` or `failed` (deleting an App adds a `removed` row to the same history). Only one Deployment runs at a time across all Apps. | release, rollout |
| **Ready** | Sẵn sàng | State of a Replica that has answered an HTTP health check successfully. Only Ready Replicas are put into a Route. | healthy, up, alive |
| **Route** | Route | Mapping from one `Host` to the set of Replicas of the Version currently receiving traffic. | rule, mapping |
| **Routing table** | Bảng định tuyến | All Routes at one point in time; always replaced as a whole. | |
| **Router** | Bộ định tuyến | The component that receives HTTP requests and forwards each one to a Replica according to the Routing table. | gateway, proxy, ingress |
| **Control plane** | Control plane | The component that receives deploy commands, drives containers and replaces the Routing table. | |
| **Version switch** | Chuyển phiên bản | Moving an App's traffic from the old Version (blue) to the new one (green). Ends when the old Version has finished its In-flight requests. | deploy (for the traffic switch alone), switch |
| **Draining** | Draining | Last stage of a Version switch: the old Version gets no new requests and finishes its In-flight requests. | |
| **In-flight request** | Request đang xử lý | A request the Router has forwarded to a Replica whose response has not been fully returned yet. | pending |
| **Route-effective time** | Thời gian route có hiệu lực | Time from the moment the Control plane receives a deploy command until the first request is served by the new Version. | |
| **Failed request** | Request lỗi | A request sent during a Version switch for which the client gets a 5xx status or a broken connection. | |
| **Synthetic load** | Tải tổng hợp | Automatically generated traffic used for measurement. | |

## Flagged ambiguities

| Word | Note |
|---|---|
| "Simulation" (mô phỏng) | This system does **not** simulate. Containers, HTTP connections and version switches are all real. Only the load used for measuring is generated; call it **Synthetic load**. |
| `Backend`, `Gateway` | The code still uses `Backend` for Replica and `Gateway` for the Router's state. The glossary terms win; rename when touching that code. |
