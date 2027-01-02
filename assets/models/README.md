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

## face_landmarks_478.onnx

- 用途：人脸 478 点关键点（468 点面部网格 + 10 点虹膜），供参考图网格变形使用，见 `docs/design.md` §3.49。
- 来源：Hugging Face `senty-au/face_landmarks_detector-ONNX`（<https://huggingface.co/senty-au/face_landmarks_detector-ONNX>），文件 `onnx/model.onnx`；由 MediaPipe Face Landmarker 的 `face_landmarks_detector.tflite` 转换为 ONNX，权重未改（上游 MediaPipe，Apache-2.0）。
- 许可证：Apache-2.0。
- SHA-256：`7d6e82dee82a1dca5fbddb282b3cc74571833a530de317fc22ae325c3358beeb`
- 输入：`input_12`，`[1, 256, 256, 3]`，NHWC，RGB，取值 0..1（原值 × 1/255），方裁并旋正到双眼水平。
- 输出：`Identity` `[1, 1, 1, 1434]`（478 × (x, y, z)，裁图像素坐标 0..256）；`Identity_1` `[1, 1, 1, 1]`（人脸存在 logit）；`Identity_2` `[1, 1]`（辅助，未使用）。

## canonical_face_model.obj

- 用途：468 点面部网格的三角拓扑（898 个三角形、36 条边界边组成一个闭环），见 `docs/design.md` §3.49。
- 来源：MediaPipe（`google-ai-edge/mediapipe` 仓库 `mediapipe/modules/face_geometry/data/canonical_face_model.obj`，<https://raw.githubusercontent.com/google-ai-edge/mediapipe/master/mediapipe/modules/face_geometry/data/canonical_face_model.obj>）。
- 许可证：Apache-2.0。
- SHA-256：`8bac80443397e113f41a8b565ea72c59390bc031d9defab289dba7bc0c54e618`
- 格式：Wavefront OBJ；468 个 `v` 顶点（x y z）与 898 个 `f` 三角形面（索引 1 基，`a/b` 形式只取顶点号）。
