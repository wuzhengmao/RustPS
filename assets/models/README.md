# 内嵌 ONNX 模型

本目录的模型以 `include_bytes!` 方式编译进 `rustps` 可执行文件，运行时离线推理，不访问外网。

## face_detection_yunet_2023mar.onnx

- 用途：人脸检测（含 5 个关键点：右眼、左眼、鼻尖、右嘴角、左嘴角），见 `docs/design.md` §3.26。
- 来源：OpenCV Zoo（<https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet>），文件 `face_detection_yunet_2023mar.onnx`。
- 许可证：Apache-2.0（OpenCV Zoo 仓库 LICENSE）。
- SHA-256：`8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4`
- 输入：`input`，`[1, 3, 640, 640]`，NCHW，BGR，取值 0..255。
- 输出：`cls_8/16/32`、`obj_8/16/32`（`[1, N, 1]`）、`bbox_8/16/32`（`[1, N, 4]`）、`kps_8/16/32`（`[1, N, 10]`），对应 stride 8/16/32，N 分别为 6400/1600/400。

## selfie_segmentation.onnx

- 用途：人像（自拍）分割蒙版，见 `docs/design.md` §3.26。
- 来源：Hugging Face `onnx-community/mediapipe_selfie_segmentation`（<https://huggingface.co/onnx-community/mediapipe_selfie_segmentation>），文件 `onnx/model.onnx`。
- 许可证：Apache-2.0。
- SHA-256：`3241ac4ad8aa35bdaf33946776db29f7c283a413aa0b0dacb9483594b4531aad`
- 输入：`pixel_values`，`[1, 3, 256, 256]`，NCHW，RGB，取值 0..1（原值 × 1/255）。
- 输出：`alphas`，`[1, 1, 256, 256]`，人像概率 0..1。
