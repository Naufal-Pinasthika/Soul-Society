# Youkoso, Watashi no Soul Society

Distributed key-value store berbasis Raft dengan backend stateful dan API Gateway stateless.

## Demo Video
https://youtu.be/FvG9eSc1hr8

## Komponen

- Raft backend: `StatefulSet` `raft` dengan 3 replica awal.
- Peer discovery: headless service `raft-svc`, sehingga pod punya DNS stabil seperti `raft-0.raft-svc`.
- API Gateway: `Deployment` `api-gateway` dengan 2 replica dan `ClusterIP` service.
- Config: `ConfigMap` `hogyoku-config`.
- Storage: `volumeClaimTemplates` per pod Raft, mounted di `/data`.
- Probes: Raft readiness/liveness memakai RPC healthcheck `/app/target/debug/raft_healthcheck`.
- Security: Namespace `raft`, ServiceAccount/RBAC minimal, dan NetworkPolicy ingress.

## Deploy Lokal Dengan Minikube

Deploy:
```bash
minikube delete
minikube start --cni calico
eval $(minikube docker-env)

docker build -t hogyoku:dev-v1 .
kubectl apply -k k8s
kubectl -n raft get pods -w
```

Port-forward:

```bash
kubectl -n raft port-forward svc/api-gateway 8080:80
```

Buka `http://localhost:8080`.


## Cek Leader Election & Log Election

Mencari leader:

```bash
for i in 0 1 2; do
  kubectl -n raft exec raft-$i -- /app/target/debug/raft_healthcheck --mode ready --addr 127.0.0.1:8000
done
```
(perlu diketahui bahwa mapping node dengan raft yakni -1), example:
- node 1 = `raft-0`
- node 2 = `raft-1`
- node 3 = `raft-2`

Mengecek log proses election

```bash
kubectl -n raft logs -f -l app=raft --prefix=true | grep -Ei "election|vote|leader|candidate|term|membership|AddNode"
```

## Set/Get Data

Set/Get data dapat dilakukan langsung pada website `http://localhost:8080` dengan:

Isi Fragment ID as "key"
Isi Reiatsu Value as "value"

atau menembak API berikut:

```bash
curl -X POST http://localhost:8080/api/set \
  -H "Content-Type: application/json" \
  -d '{"key":"hogyoku","value":"aizen"}'

curl http://localhost:8080/api/get/hogyoku
```

## Hapus Leader / Chaos Engineering

Hapus pod leader:

```bash
kubectl -n raft delete pod raft-0
kubectl -n raft get pods -w
```

Kubernetes akan secara otomatis membuat suatu pod baru dan akan meng-assign ke raft yang terhapus lewat mekanisme StatefulSet

Setelah pod kembali Ready, cek data
http://localhost:8080`.

Data yang sudah committed tetap aman karena log/state disimpan di PVC 

## Probes

Readiness Raft gagal sampai node sudah menjadi bagian cluster aktif. Liveness gagal jika RPC actor tidak bisa menjawab status.

```bash
kubectl -n raft rollout restart statefulset/raft
kubectl -n raft get pods -w
kubectl -n raft describe pod raft-0
```

Saat booting, pod dapat terlihat `0/1 Running` sebelum menjadi `1/1 Running`.

## Bonus: Scaling 3 ke 5 dan Membership Change

Cluster awal tetap 3 node. Node dengan ID lebih besar dari `INITIAL_CLUSTER_SIZE` otomatis bootstrap ke `CONTACT_NODE_ADDRESS` dan meminta leader menjalankan `AddNode`.

```bash
kubectl -n raft logs -f -l app=raft --prefix=true | grep -Ei "joining existing|Adding new node|Membership updated|Successfully joined|AddNode"
```

Di terminal lain:

```bash
kubectl -n raft scale statefulset/raft --replicas=5
kubectl -n raft get pods -w
```

Cek status semua node:

```bash
for i in 0 1 2 3 4; do
  kubectl -n raft exec raft-$i -- /app/target/debug/raft_healthcheck --mode ready --addr 127.0.0.1:8000
done
```

Expected: cluster size menjadi 5 dan data lama tetap bisa dibaca dari API Gateway.

## Bonus: NetworkPolicy

Manifest menerapkan default-deny ingress, lalu hanya mengizinkan:

- HTTP ke pod `api-gateway` port 8080.
- RPC Raft port 8000 dari pod `raft` dan `api-gateway`.

Demo akses internal Raft dari namespace luar:

```bash
kubectl run np-test --rm -it --restart=Never \
  --image=hogyoku:dev-v1 \
  --image-pull-policy=Never \
  --command \
  -- /bin/bash -ec 'if timeout 3 bash -c "echo > /dev/tcp/raft-client.raft.svc.cluster.local/8000"; then echo "UNEXPECTED: raft rpc reachable"; exit 1; else echo "EXPECTED: raft rpc blocked"; fi'
```

Expected: koneksi ke port internal Raft gagal. Jika masih reachable di Minikube, cluster sedang memakai CNI yang tidak meng-enforce NetworkPolicy; buat ulang Minikube dengan `minikube start --cni calico`.

Demo akses API Gateway:

```bash
kubectl run np-test --rm -it --restart=Never \
  --image=hogyoku:dev-v1 \
  --image-pull-policy=Never \
  --command \
  -- /bin/bash -ec 'timeout 3 bash -c "echo > /dev/tcp/api-gateway.raft.svc.cluster.local/80" && echo "EXPECTED: api gateway reachable"'
```

Expected: koneksi berhasil.

## Bonus: Namespace Isolation dan RBAC

Semua resource berada di namespace `raft`. Workload memakai ServiceAccount `hogyoku-runtime`, token API dimatikan, dan Role tidak memiliki permission karena aplikasi tidak perlu Kubernetes API.

```bash
kubectl -n raft auth can-i list pods --as=system:serviceaccount:raft:hogyoku-runtime
kubectl -n raft auth can-i get configmaps --as=system:serviceaccount:raft:hogyoku-runtime
```

Expected: `no`.

## Bonus: Chaos Engineering

Kill 1 node pada quorum 3:

```bash
kubectl -n raft delete pod raft-1
kubectl -n raft get pods -w
curl http://localhost:8080/api/get/hogyoku
```

Setelah scale ke 5, kill 2 node:

```bash
kubectl -n raft delete pod raft-3 raft-4
kubectl -n raft get pods -w
curl http://localhost:8080/api/get/hogyoku
```

Kill leader dan ukur recovery:

```bash
date +%T
kubectl -n raft delete pod <leader-pod>
kubectl -n raft logs -f -l app=raft --prefix=true | grep -Ei "Won election|Becoming LEADER"
date +%T
```

## AI Usage
Saya menggunakan ChatGPT & Codex untuk membantu saya mengimplementasikan kubernetes manifest dan mem-fix kode rust yang ada pada proyek ini, serta menggunakan Gemini untuk perihal menanyakan terkait teori mengenai Raft, Kubernetes, dsb.

https://drive.google.com/drive/folders/1i7RCVTWN_edd65DxhoGUZZYpSaB_VbCo?usp=sharing
